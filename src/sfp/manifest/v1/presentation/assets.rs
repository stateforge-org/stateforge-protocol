//! Content checks for embedded SVG and PNG presentation assets.

use miniz_oxide::inflate::stream::{InflateState, inflate};
use miniz_oxide::{DataFormat, MZFlush, MZStatus};

use super::Result;
use crate::sfp::manifest::v1::PresentationAsset;
use crate::sfp::manifest::v1::contract::{
    ALLOWED_PRESENTATION_MEDIA_TYPES, MAX_PRESENTATION_ASSET_DIMENSION,
    MAX_PRESENTATION_PNG_DECODED_BYTES, MAX_SCHEMA_NODES,
};
use crate::sfp::manifest::v1::validation::ManifestViolation;

const SVG_NAMESPACE: &str = "http://www.w3.org/2000/svg";
const SAFE_SVG_ELEMENTS: [&str; 18] = [
    "circle",
    "clipPath",
    "defs",
    "desc",
    "ellipse",
    "g",
    "line",
    "linearGradient",
    "mask",
    "path",
    "polygon",
    "polyline",
    "radialGradient",
    "rect",
    "stop",
    "svg",
    "symbol",
    "title",
];
const SAFE_SVG_ATTRIBUTES: [&str; 37] = [
    "aria-hidden",
    "aria-label",
    "clip-path",
    "cx",
    "cy",
    "d",
    "fill",
    "fill-opacity",
    "gradientTransform",
    "gradientUnits",
    "height",
    "id",
    "mask",
    "offset",
    "opacity",
    "points",
    "preserveAspectRatio",
    "r",
    "role",
    "rx",
    "ry",
    "stop-color",
    "stop-opacity",
    "stroke",
    "stroke-linecap",
    "stroke-linejoin",
    "stroke-opacity",
    "stroke-width",
    "transform",
    "viewBox",
    "width",
    "x",
    "x1",
    "x2",
    "y",
    "y1",
    "y2",
];

const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";
const PNG_SAFE_CHUNKS: [&[u8; 4]; 5] = [b"IHDR", b"PLTE", b"IDAT", b"IEND", b"tRNS"];
const PNG_DECODE_CHUNK_BYTES: usize = 64 * 1024;
const PNG_MAX_FILTER_TYPE: u8 = 4;

pub(super) fn validate_content(asset: &PresentationAsset) -> Result<()> {
    if !ALLOWED_PRESENTATION_MEDIA_TYPES.contains(&asset.media_type.as_str()) {
        return Err(ManifestViolation::AssetMediaType);
    }
    if asset.media_type == "image/svg+xml" {
        return validate_svg(&asset.content);
    }
    if png_dimensions(&asset.content).ok_or(ManifestViolation::InvalidPng)?
        != (asset.width, asset.height)
    {
        return Err(ManifestViolation::AssetDimensionsMismatch);
    }
    Ok(())
}

fn validate_svg(content: &[u8]) -> Result<()> {
    let upper = content.to_ascii_uppercase();
    if contains(&upper, b"<!DOCTYPE") || contains(&upper, b"<!ENTITY") {
        return Err(ManifestViolation::UnsafeSvgConstruct);
    }
    let text = std::str::from_utf8(content).map_err(|_| ManifestViolation::InvalidSvg)?;
    let document = roxmltree::Document::parse(text).map_err(|_| ManifestViolation::InvalidSvg)?;
    let root = document.root_element();
    if root.tag_name().name() != "svg" || root.attribute("viewBox").is_none() {
        return Err(ManifestViolation::SvgRootViewBox);
    }
    for (count, element) in root
        .descendants()
        .filter(roxmltree::Node::is_element)
        .enumerate()
    {
        if count >= MAX_SCHEMA_NODES {
            return Err(ManifestViolation::SvgNodeLimit);
        }
        let name = element.tag_name();
        if !matches!(name.namespace(), None | Some(SVG_NAMESPACE))
            || !SAFE_SVG_ELEMENTS.contains(&name.name())
        {
            return Err(ManifestViolation::UnsafeSvgElement);
        }
        for attribute in element.attributes() {
            if attribute.namespace().is_some() || !SAFE_SVG_ATTRIBUTES.contains(&attribute.name()) {
                return Err(ManifestViolation::UnsafeSvgAttribute);
            }
            let lowered = attribute.value().to_lowercase();
            if lowered.contains("javascript:")
                || lowered.contains("data:")
                || (lowered.contains("url(") && !is_local_reference(attribute.value()))
            {
                return Err(ManifestViolation::UnsafeSvgReference);
            }
        }
    }
    Ok(())
}

/// Whether the whole value is `url(#id)` naming a fragment in the same SVG.
fn is_local_reference(value: &str) -> bool {
    let Some(identifier) = value
        .strip_prefix("url(#")
        .and_then(|rest| rest.strip_suffix(')'))
    else {
        return false;
    };
    let mut characters = identifier.chars();
    characters
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic() || first == '_')
        && characters.all(|character| {
            character.is_ascii_alphanumeric() || matches!(character, '_' | '.' | ':' | '-')
        })
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack
        .windows(needle.len())
        .any(|window| window == needle)
}

struct PngHeader {
    width: u32,
    height: u32,
    bit_depth: u8,
    color_type: u8,
    interlaced: bool,
}

/// Validate a bounded, static PNG and return its declared dimensions.
fn png_dimensions(content: &[u8]) -> Option<(u32, u32)> {
    let mut remaining = content.strip_prefix(PNG_SIGNATURE)?;
    let mut header: Option<PngHeader> = None;
    let mut image_data = Vec::new();
    let mut saw_image_data = false;
    while remaining.len() >= 12 {
        let length = usize::try_from(u32::from_be_bytes(remaining[..4].try_into().ok()?)).ok()?;
        let kind: &[u8; 4] = remaining[4..8].try_into().ok()?;
        let data = remaining.get(8..8_usize.checked_add(length)?)?;
        let stored_crc = remaining.get(8 + length..12 + length)?;
        if !PNG_SAFE_CHUNKS.contains(&kind)
            || u32::from_be_bytes(stored_crc.try_into().ok()?) != crc32(&remaining[4..8 + length])
        {
            return None;
        }
        match &header {
            None => header = Some(read_header(kind, data)?),
            Some(_) if kind == b"IHDR" => return None,
            Some(_) => {}
        }
        if kind == b"IDAT" {
            saw_image_data = true;
            image_data.extend_from_slice(data);
        } else if saw_image_data && kind != b"IEND" {
            return None;
        }
        remaining = &remaining[12 + length..];
        if kind == b"IEND" {
            if length != 0 || !saw_image_data || !remaining.is_empty() {
                return None;
            }
            let header = header?;
            validate_image_data(&image_data, &header)?;
            return Some((header.width, header.height));
        }
    }
    None
}

fn read_header(kind: &[u8; 4], data: &[u8]) -> Option<PngHeader> {
    if kind != b"IHDR" || data.len() != 13 {
        return None;
    }
    let header = PngHeader {
        width: u32::from_be_bytes(data[..4].try_into().ok()?),
        height: u32::from_be_bytes(data[4..8].try_into().ok()?),
        bit_depth: data[8],
        color_type: data[9],
        interlaced: data[12] == 1,
    };
    let valid_depths: &[u8] = match header.color_type {
        0 => &[1, 2, 4, 8, 16],
        2 | 4 | 6 => &[8, 16],
        3 => &[1, 2, 4, 8],
        _ => &[],
    };
    let in_range = |dimension| (1..=MAX_PRESENTATION_ASSET_DIMENSION).contains(&dimension);
    (in_range(header.width)
        && in_range(header.height)
        && valid_depths.contains(&header.bit_depth)
        && data[10..12] == [0, 0]
        && data[12] <= 1)
        .then_some(header)
}

/// Decode IDAT data in bounded steps and require exact scanline framing.
fn validate_image_data(compressed: &[u8], header: &PngHeader) -> Option<()> {
    let scanlines = scanline_lengths(header);
    let decoded_bytes: usize = scanlines.iter().map(|length| length + 1).sum();
    if decoded_bytes > MAX_PRESENTATION_PNG_DECODED_BYTES {
        return None;
    }
    let mut state = InflateState::new_boxed(DataFormat::Zlib);
    let mut output = vec![0; PNG_DECODE_CHUNK_BYTES];
    let mut input = compressed;
    let mut row = 0;
    let mut row_remaining = 0;
    loop {
        let result = inflate(&mut state, input, &mut output, MZFlush::None);
        let status = result.status.ok()?;
        input = &input[result.bytes_consumed..];
        for &byte in &output[..result.bytes_written] {
            if row_remaining == 0 {
                if row >= scanlines.len() || byte > PNG_MAX_FILTER_TYPE {
                    return None;
                }
                row_remaining = scanlines[row];
                row += 1;
            } else {
                row_remaining -= 1;
            }
        }
        if status == MZStatus::StreamEnd {
            break;
        }
        if result.bytes_written == 0 && result.bytes_consumed == 0 {
            return None;
        }
    }
    (input.is_empty() && row == scanlines.len() && row_remaining == 0).then_some(())
}

fn scanline_lengths(header: &PngHeader) -> Vec<usize> {
    let channels: usize = match header.color_type {
        2 => 3,
        4 => 2,
        6 => 4,
        _ => 1,
    };
    let bits_per_pixel = channels * usize::from(header.bit_depth);
    let width = header.width as usize;
    let height = header.height as usize;
    let row_bytes = |pixels: usize| (pixels * bits_per_pixel).div_ceil(8);
    if !header.interlaced {
        return vec![row_bytes(width); height];
    }
    const ADAM7: [(usize, usize, usize, usize); 7] = [
        (0, 0, 8, 8),
        (4, 0, 8, 8),
        (0, 4, 4, 8),
        (2, 0, 4, 4),
        (0, 2, 2, 4),
        (1, 0, 2, 2),
        (0, 1, 1, 2),
    ];
    let mut rows = Vec::new();
    for (x_start, y_start, x_step, y_step) in ADAM7 {
        if width <= x_start || height <= y_start {
            continue;
        }
        let pass_width = (width - x_start).div_ceil(x_step);
        let pass_height = (height - y_start).div_ceil(y_step);
        rows.extend(std::iter::repeat_n(row_bytes(pass_width), pass_height));
    }
    rows
}

/// The CRC-32 (IEEE) checksum PNG chunks use.
fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = u32::MAX;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = if crc & 1 == 1 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}
