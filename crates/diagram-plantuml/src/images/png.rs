//! PNG files: the size of given ones, and new ones from pixels.
use super::{Picture, Refusal};
use crate::scene::ImageFormat;

const SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";

/// A PNG file as it is; only its size is read.
pub(super) fn read(bytes: Vec<u8>) -> Result<Picture, Refusal> {
    let header = bytes
        .strip_prefix(SIGNATURE)
        .and_then(|rest| rest.get(4..)?.strip_prefix(b"IHDR"))
        .ok_or("it is no PNG file")?;
    let side = |at: usize| {
        let bytes = header.get(at..at + 4)?.try_into().ok()?;
        Some(f64::from(u32::from_be_bytes(bytes)))
    };
    let size = side(0).zip(side(4)).ok_or("it is no PNG file")?;
    Picture::new(size, ImageFormat::Png, bytes)
}

/// A file of `pixels`, each red, green and blue.
pub(super) fn write((width, height): (usize, usize), pixels: &[u8]) -> Vec<u8> {
    const COLOR_OF_EIGHT_BITS: [u8; 5] = [8, 2, 0, 0, 0];
    let sides = [width, height].map(|side| (side as u32).to_be_bytes());
    let header = [&sides[0][..], &sides[1], &COLOR_OF_EIGHT_BITS].concat();
    let rows = pixels.chunks((3 * width).max(1));
    let filtered: Vec<u8> = rows.flat_map(|row| [&[0], row].concat()).collect();
    let data = miniz_oxide::deflate::compress_to_vec_zlib(&filtered, 6);
    [
        SIGNATURE,
        &chunk(b"IHDR", &header),
        &chunk(b"IDAT", &data),
        &chunk(b"IEND", &[]),
    ]
    .concat()
}

fn chunk(kind: &[u8; 4], data: &[u8]) -> Vec<u8> {
    let length = (data.len() as u32).to_be_bytes();
    let body = [kind, data].concat();
    let sum = checksum(&body).to_be_bytes();
    [&length[..], &body, &sum].concat()
}

/// CRC-32 as PNG uses it.
fn checksum(bytes: &[u8]) -> u32 {
    let step = |sum: u32, _| match sum & 1 {
        1 => (sum >> 1) ^ 0xedb8_8320,
        _ => sum >> 1,
    };
    let sum = bytes.iter().fold(u32::MAX, |sum, byte| {
        (0..8).fold(sum ^ u32::from(*byte), step)
    });
    !sum
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_write_files_that_can_be_read() {
        // given
        let pixels = [255, 0, 0, 0, 255, 0];
        // when
        let picture = read(write((2, 1), &pixels)).unwrap();
        // then
        assert_eq!((picture.width, picture.height), (2., 1.));
    }

    #[test]
    fn should_sum_like_every_other_writer() {
        assert_eq!(checksum(b"IEND"), 0xae42_6082);
    }

    #[test]
    fn should_refuse_cut_and_huge_files() {
        // given
        let file = write((1, 1), &[0; 3]);
        let huge = [&file[..16], &[0x7f, 0xff, 0xff, 0xff], &file[20..]].concat();
        for bytes in [file[..20].to_vec(), Vec::new(), huge] {
            // when
            let picture = read(bytes);
            // then
            assert!(picture.is_err());
        }
    }
}
