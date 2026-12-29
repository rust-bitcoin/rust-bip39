use core::cmp::Ordering;

const WORD_COUNT: usize = 2048;
const WORDS_PER_BLOCK: usize = 16;
const BLOCK_COUNT: usize = WORD_COUNT / WORDS_PER_BLOCK;
const LENGTH_BITS: usize = 3;
const LENGTH_MASK: u64 = (1 << LENGTH_BITS) - 1;
const OFFSET_BITS: usize = 16;

pub(super) type Blocks = [u64; BLOCK_COUNT];

/// A word list stored as one string holding all words back to back, plus an index to find the
/// word boundaries.
///
/// A word's byte length is `base + step * n`, where `n` is its 3-bit encoded length. Each index
/// entry covers sixteen words: the byte offset of the first one in the low 16 bits, followed by
/// the sixteen encoded lengths. Lists in which all words have the same length need no index.
///
/// Compared to an array of `&str`, this avoids storing a pointer and a length for every word.
pub(super) struct WordList {
	text: &'static str,
	base: usize,
	step: usize,
	blocks: Option<&'static Blocks>,
}

const fn gcd(mut a: usize, mut b: usize) -> usize {
	while b != 0 {
		let remainder = a % b;
		a = b;
		b = remainder;
	}
	a
}

/// Returns the shortest word length and the largest step that all word lengths are a multiple of
/// away from it. The step is zero if all words have the same length.
const fn base_and_step(words: &[&str; WORD_COUNT]) -> (usize, usize) {
	let mut base = words[0].len();
	let mut i = 1;
	while i < WORD_COUNT {
		if words[i].len() < base {
			base = words[i].len();
		}
		i += 1;
	}

	let mut step = 0;
	i = 0;
	while i < WORD_COUNT {
		step = gcd(step, words[i].len() - base);
		i += 1;
	}
	(base, step)
}

/// Whether all block offsets and word lengths of the list can be encoded.
pub(super) const fn is_encodable(words: &[&str; WORD_COUNT]) -> bool {
	let (base, step) = base_and_step(words);
	let mut text_len = 0;
	let mut i = 0;
	while i < WORD_COUNT {
		let len = words[i].len();
		if len - base > LENGTH_MASK as usize * step {
			return false;
		}
		text_len += len;
		i += 1;
	}
	text_len < 1 << OFFSET_BITS
}

pub(super) const fn build_blocks(words: &[&str; WORD_COUNT]) -> Blocks {
	let (base, step) = base_and_step(words);
	let mut blocks = [0; BLOCK_COUNT];
	let mut offset = 0;
	let mut i = 0;
	while i < WORD_COUNT && step != 0 {
		let len = words[i].len();
		if i % WORDS_PER_BLOCK == 0 {
			blocks[i / WORDS_PER_BLOCK] = offset as u64;
		}
		let encoded = ((len - base) / step) as u64;
		blocks[i / WORDS_PER_BLOCK] |=
			encoded << (OFFSET_BITS + LENGTH_BITS * (i % WORDS_PER_BLOCK));
		offset += len;
		i += 1;
	}
	blocks
}

impl WordList {
	/// `text` must be the concatenation of `words`, and `blocks` the result of [`build_blocks`]
	/// for them.
	pub(super) const fn new(
		text: &'static str,
		words: &[&str; WORD_COUNT],
		blocks: &'static Blocks,
	) -> Self {
		let (base, step) = base_and_step(words);
		let blocks = if step == 0 {
			None
		} else {
			Some(blocks)
		};
		WordList {
			text,
			base,
			step,
			blocks,
		}
	}

	fn word_len(&self, lengths: u64) -> usize {
		self.base + self.step * (lengths & LENGTH_MASK) as usize
	}

	pub(super) fn word_at(&self, index: usize) -> Option<&'static str> {
		if index >= WORD_COUNT {
			return None;
		}
		let (start, len) = match self.blocks {
			Some(blocks) => {
				let block = blocks[index / WORDS_PER_BLOCK];
				let mut start = (block & ((1 << OFFSET_BITS) - 1)) as usize;
				let mut lengths = block >> OFFSET_BITS;
				for _ in 0..index % WORDS_PER_BLOCK {
					start += self.word_len(lengths);
					lengths >>= LENGTH_BITS;
				}
				(start, self.word_len(lengths))
			}
			None => (index * self.base, self.base),
		};
		self.text.get(start..start + len)
	}

	pub(super) fn iter(&'static self) -> impl Iterator<Item = &'static str> + Clone {
		(0..WORD_COUNT).scan(self.text, move |remaining, index| {
			// The remaining text starts at the next word, so only its length needs decoding.
			let len = match self.blocks {
				Some(blocks) => {
					let shift = OFFSET_BITS + LENGTH_BITS * (index % WORDS_PER_BLOCK);
					self.word_len(blocks[index / WORDS_PER_BLOCK] >> shift)
				}
				None => self.base,
			};
			let (word, rest) = remaining.split_at(len);
			*remaining = rest;
			Some(word)
		})
	}

	/// Finds the index of the given word, assuming the list is sorted.
	pub(super) fn binary_search(&self, word: &str) -> Option<usize> {
		let mut low = 0;
		let mut high = WORD_COUNT;
		while low < high {
			let mid = low + (high - low) / 2;
			match self.word_at(mid)?.cmp(word) {
				Ordering::Less => low = mid + 1,
				Ordering::Greater => high = mid,
				Ordering::Equal => return Some(mid),
			}
		}
		None
	}
}
