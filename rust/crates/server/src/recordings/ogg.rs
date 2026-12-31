//! Writes sound in the format Ogg Opus, which every browser and most players know.
//!
//! It consists of pages that each stand on their own. So a file that ends too early, because the app did, plays until
//! there. Every page also says at what time it ends, so players find any place without a table of contents.
//!
//! The rules are in RFC 3533 (pages) and RFC 7845 (Opus in them).

use std::{
    io::{self, Write},
    ops::Range,
};

/// Opus counts time in steps of this size, whatever the microphone does.
const PER_SECOND: u64 = 48_000;
/// What the decoder leaves out at the start, until it is in step. All browsers use this much.
const LEAD_IN: u16 = 312;
/// A page has room for this many pieces of up to 255 bytes.
const SEGMENTS: usize = 255;

/// The size of a file without any sound, which only says what it would be.
pub const EMPTY: u64 = 127;

const FIRST_PAGE: u8 = 2;
const LAST_PAGE: u8 = 4;

pub struct OggOpus<W> {
    out: W,
    pages: u32,
    /// All samples until now.
    samples: u64,
}

impl<W: Write> OggOpus<W> {
    pub fn new(out: W) -> io::Result<Self> {
        let mut file = Self { out, pages: 0, samples: 0 };
        let mut head = b"OpusHead\x01\x01".to_vec();
        head.extend(LEAD_IN.to_le_bytes());
        head.extend((PER_SECOND as u32).to_le_bytes());
        // Neither louder nor quieter, and nothing special about the only channel.
        head.extend([0, 0, 0]);
        file.page(FIRST_PAGE, &[&head])?;
        let maker = b"Preview++";
        let mut tags = b"OpusTags".to_vec();
        tags.extend((maker.len() as u32).to_le_bytes());
        tags.extend(maker);
        tags.extend([0; 4]);
        file.page(0, &[&tags])?;
        Ok(file)
    }

    /// Adds packets of the encoder, and makes sure that they are on their way to the disk.
    pub fn write(&mut self, packets: &[&[u8]]) -> io::Result<()> {
        let mut rest = packets;
        while !rest.is_empty() {
            let mut room = SEGMENTS;
            let fits = rest.iter().take_while(|packet| {
                let needs = packet.len() / 255 + 1;
                let is_enough = needs <= room;
                room = room.saturating_sub(needs);
                is_enough
            });
            // One that is too large for any page is no sound.
            let count = fits.count();
            let (page, later) = rest.split_at(count.max(1));
            if count > 0 {
                self.samples += page.iter().map(|packet| samples(packet)).sum::<u64>();
                self.page(0, page)?;
            }
            rest = later;
        }
        self.out.flush()
    }

    /// Says that nothing is missing.
    pub fn finish(mut self) -> io::Result<()> {
        self.page(LAST_PAGE, &[])?;
        self.out.flush()
    }

    pub fn milliseconds(&self) -> u64 {
        self.samples * 1000 / PER_SECOND
    }

    fn page(&mut self, flags: u8, packets: &[&[u8]]) -> io::Result<()> {
        const CHECKSUM: Range<usize> = 22..26;
        let mut page = b"OggS\0".to_vec();
        page.push(flags);
        page.extend(self.samples.to_le_bytes());
        // Which of several streams this belongs to. There is only one.
        page.extend(1u32.to_le_bytes());
        page.extend(self.pages.to_le_bytes());
        page.extend([0; 4]);
        let mut sizes = Vec::new();
        for packet in packets {
            sizes.extend(std::iter::repeat_n(255, packet.len() / 255));
            sizes.push((packet.len() % 255) as u8);
        }
        page.push(sizes.len() as u8);
        page.extend(sizes);
        packets.iter().for_each(|packet| page.extend(*packet));
        let checksum = checksum(&page);
        page[CHECKSUM].copy_from_slice(&checksum.to_le_bytes());
        self.pages += 1;
        self.out.write_all(&page)
    }
}

/// How much sound is in a packet. Its first byte says how long its frames are, and how many there are of them
/// (RFC 6716, 3.1).
fn samples(packet: &[u8]) -> u64 {
    let Some(first) = packet.first() else { return 0 };
    let kind = first >> 3;
    let frame = match kind {
        0..12 => [480, 960, 1920, 2880][usize::from(kind % 4)],
        12..16 => [480, 960][usize::from(kind % 2)],
        _ => [120, 240, 480, 960][usize::from(kind % 4)],
    };
    let count = match first & 3 {
        0 => 1,
        1 | 2 => 2,
        _ => packet.get(1).map_or(0, |second| u64::from(second & 63)),
    };
    frame * count
}

/// The one that Ogg wants: the usual polynomial, but from the highest bit to the lowest.
fn checksum(page: &[u8]) -> u32 {
    page.iter().fold(0, |sum, byte| {
        let sum = sum ^ u32::from(*byte) << 24;
        (0..8).fold(sum, |sum, _| if sum & 1 << 31 == 0 { sum << 1 } else { sum << 1 ^ 0x04c1_1db7 })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 20 milliseconds at a time, as browsers send it.
    const TOC: u8 = 0b1111_1000;

    fn pages(file: &[u8]) -> Vec<&[u8]> {
        let mut starts: Vec<_> =
            file.windows(5).enumerate().filter(|(_, w)| w == b"OggS\0").map(|(at, _)| at).collect();
        starts.push(file.len());
        starts.windows(2).map(|pair| &file[pair[0]..pair[1]]).collect()
    }

    fn ends_at(page: &[u8]) -> u64 {
        u64::from_le_bytes(page[6..14].try_into().unwrap())
    }

    #[test]
    fn pages_say_what_is_in_them_and_when_they_end() {
        let mut file = Vec::new();
        let mut ogg = OggOpus::new(&mut file).unwrap();
        let (short, long) = ([TOC, 1, 2], [&[TOC][..], &[7; 299]].concat());
        ogg.write(&[&short, &long]).unwrap();
        assert_eq!(ogg.milliseconds(), 40);
        ogg.write(&[&short]).unwrap();
        ogg.finish().unwrap();
        let pages = pages(&file);
        assert_eq!(pages.iter().map(|page| page[5]).collect::<Vec<_>>(), [FIRST_PAGE, 0, 0, 0, LAST_PAGE]);
        assert_eq!(pages.iter().map(|page| ends_at(page)).collect::<Vec<_>>(), [0, 0, 1920, 2880, 2880]);
        assert_eq!(&pages[0][28..36], b"OpusHead");
        assert_eq!((pages[2][26], &pages[2][27..30]), (3, &[3u8, 255, 45][..]));
        assert_eq!(pages[2].len(), 30 + 3 + 300);
        for page in pages {
            let mut blank = page.to_vec();
            blank[22..26].fill(0);
            assert_eq!(checksum(&blank).to_le_bytes(), page[22..26]);
        }
    }

    #[test]
    fn a_file_without_sound_has_always_the_same_size() {
        let mut file = Vec::new();
        OggOpus::new(&mut file).unwrap().finish().unwrap();
        assert_eq!(file.len() as u64, EMPTY);
    }

    #[test]
    fn a_page_never_gets_too_full() {
        let mut file = Vec::new();
        let mut ogg = OggOpus::new(&mut file).unwrap();
        let packet = [TOC; 300];
        ogg.write(&vec![&packet[..]; 200]).unwrap();
        assert_eq!(ogg.milliseconds(), 4000);
        let pages = pages(&file);
        assert_eq!(pages.len(), 4);
        assert_eq!(pages[2][26], 254);
        assert_eq!(pages[3][26], 146);
    }

    #[test]
    fn packets_know_how_long_they_are() {
        assert_eq!(
            [&[TOC][..], &[TOC | 1], &[TOC | 3, 3], &[0], &[3 << 3], &[TOC | 3], &[]].map(samples),
            [960, 1920, 2880, 480, 2880, 0, 0]
        );
    }

    #[test]
    fn the_checksum_is_the_one_of_ogg() {
        // What others say it is for these digits.
        assert_eq!(checksum(b"123456789"), 0x89a1_897f);
    }
}
