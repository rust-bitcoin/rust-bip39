// `Hash` only needs to be in scope for `bitcoin_hashes` versions that expose the hash
// constructors as trait methods rather than inherent ones.
#[allow(unused_imports)]
use bitcoin_hashes::Hash;
use bitcoin_hashes::{sha512, HashEngine};

#[cfg(feature = "async")]
use crate::{PBKDF2_BYTES, PBKDF2_ROUNDS};

const SHA512_LEN: usize = 64;

/// A keyed HMAC-SHA512 state, built on the plain SHA512 engine as the HMAC API differs between
/// the supported `bitcoin_hashes` versions.
#[derive(Clone)]
struct HmacEngine {
	iengine: sha512::HashEngine,
	oengine: sha512::HashEngine,
}

impl HmacEngine {
	fn input(&mut self, data: &[u8]) {
		self.iengine.input(data);
	}

	fn finalize(self) -> [u8; SHA512_LEN] {
		let HmacEngine {
			iengine,
			mut oengine,
		} = self;
		let ihash = sha512::Hash::from_engine(iengine).to_byte_array();
		oengine.input(&ihash);
		sha512::Hash::from_engine(oengine).to_byte_array()
	}
}

const SALT_PREFIX: &'static str = "mnemonic";

/// Calculate the binary size of the mnemonic.
fn mnemonic_byte_len<M>(mnemonic: M) -> usize
	where M: Iterator<Item = &'static str> + Clone,
{
	let mut len = 0;
	for (i, word) in mnemonic.enumerate() {
		if i > 0 {
			len += 1;
		}
		len += word.len();
	}
	len
}

/// Wrote the mnemonic in binary form into the hash engine.
fn mnemonic_write_into<M>(mnemonic: M, engine: &mut sha512::HashEngine)
	where M: Iterator<Item = &'static str> + Clone,
{
	for (i, word) in mnemonic.enumerate() {
		if i > 0 {
			engine.input(" ".as_bytes());
		}
		engine.input(word.as_bytes());
	}
}

/// Create an HMAC engine from the passphrase.
/// We need a special method because we can't allocate a new byte
/// vector for the entire serialized mnemonic.
// Keep the SHA-512 temporaries for key setup and block_round in separate stack frames.
#[inline(never)]
fn create_hmac_engine<M>(mnemonic: M) -> HmacEngine
	where M: Iterator<Item = &'static str> + Clone,
{
	// Inner code is borrowed from the bitcoin_hashes::hmac::HmacEngine::new method.
	let mut ipad = [0x36u8; 128];
	let mut opad = [0x5cu8; 128];
	let mut iengine = sha512::Hash::engine();
	let mut oengine = sha512::Hash::engine();

	if mnemonic_byte_len(mnemonic.clone()) > sha512::HashEngine::BLOCK_SIZE {
		let hash = {
			let mut engine = sha512::Hash::engine();
			mnemonic_write_into(mnemonic, &mut engine);
			sha512::Hash::from_engine(engine).to_byte_array()
		};

		for (b_i, b_h) in ipad.iter_mut().zip(&hash[..]) {
			*b_i ^= *b_h;
		}
		for (b_o, b_h) in opad.iter_mut().zip(&hash[..]) {
			*b_o ^= *b_h;
		}
	} else {
		// First modify the first elements from the prefix.
		let mut cursor = 0;
		for (i, word) in mnemonic.enumerate() {
			if i > 0 {
				ipad[cursor] ^= ' ' as u8;
				opad[cursor] ^= ' ' as u8;
				cursor += 1;
			}
			for (b_i, b_h) in ipad.iter_mut().skip(cursor).zip(word.as_bytes()) {
				*b_i ^= *b_h;
			}
			for (b_o, b_h) in opad.iter_mut().skip(cursor).zip(word.as_bytes()) {
				*b_o ^= *b_h;
			}
			cursor += word.len();
			assert!(cursor <= sha512::HashEngine::BLOCK_SIZE, "mnemonic_byte_len is broken");
		}
	};

	iengine.input(&ipad[..sha512::HashEngine::BLOCK_SIZE]);
	oengine.input(&opad[..sha512::HashEngine::BLOCK_SIZE]);
	HmacEngine {
		iengine,
		oengine,
	}
}

// Method borrowed from rust-bitcoin's endian module.
#[inline]
fn u32_to_array_be(val: u32) -> [u8; 4] {
	let mut res = [0; 4];
	for i in 0..4 {
		res[i] = ((val >> (4 - i - 1) * 8) & 0xff) as u8;
	}
	res
}

#[inline]
fn xor(res: &mut [u8], salt: &[u8]) {
	debug_assert!(salt.len() >= res.len(), "length mismatch in xor");

	res.iter_mut().zip(salt.iter()).for_each(|(a, b)| *a ^= b);
}

/// Compute one PBKDF2 round in place, retaining its HMAC as input to the next round.
#[inline(never)]
fn block_round(
	prf: &HmacEngine,
	unprefixed_salt: &[u8],
	block_index: usize,
	round: usize,
	salt: &mut [u8; SHA512_LEN],
) {
	let mut prfc = prf.clone();
	if round == 0 {
		prfc.input(SALT_PREFIX.as_bytes());
		prfc.input(unprefixed_salt);
		prfc.input(&u32_to_array_be((block_index + 1) as u32));
	} else {
		prfc.input(salt);
	}
	*salt = prfc.finalize();
}

/// PBKDF2-HMAC-SHA512 implementation using bitcoin_hashes.
pub(crate) fn pbkdf2<M>(mnemonic: M, unprefixed_salt: &[u8], c: usize, res: &mut [u8])
	where M: Iterator<Item = &'static str> + Clone,
{
	let prf = create_hmac_engine(mnemonic);

	for (i, chunk) in res.chunks_mut(SHA512_LEN).enumerate() {
		for v in chunk.iter_mut() {
			*v = 0;
		}

		let mut salt = [0; SHA512_LEN];
		// The first HMAC is computed even when c is zero.
		for round in 0..c.max(1) {
			block_round(&prf, unprefixed_salt, i, round, &mut salt);
			xor(chunk, &salt);
		}
	}
}

/// Async version of `pbkdf2`, yielding after each round.
#[cfg(feature = "async")]
pub(crate) async fn pbkdf2_async<M, F, Fut>(
	mnemonic: M,
	unprefixed_salt: &[u8],
	mut yield_now: F,
) -> [u8; PBKDF2_BYTES]
where
	M: Iterator<Item = &'static str> + Clone,
	F: FnMut() -> Fut,
	Fut: core::future::Future<Output = ()>,
{
	let prf = create_hmac_engine(mnemonic);
	let mut salt = [0; SHA512_LEN];
	let mut seed = [0; PBKDF2_BYTES];
	for round in 0..PBKDF2_ROUNDS {
		block_round(&prf, unprefixed_salt, 0, round, &mut salt);
		xor(&mut seed, &salt);
		yield_now().await;
	}
	seed
}
