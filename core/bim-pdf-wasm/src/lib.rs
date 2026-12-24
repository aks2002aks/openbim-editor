//! Reading a page of a PDF as a picture, with the pure-Rust `hayro` renderer.
//!
//! This is a module of its own, apart from the modelling core, because the
//! renderer and the fonts it carries are several megabytes: the editor
//! fetches it only when someone links a PDF.

use wasm_bindgen::prelude::*;

/// A page as pixels: the picture's size, how many pages the file has, and
/// four bytes a pixel (red, green, blue, alpha), row by row.
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub pages: u32,
    pub rgba: Vec<u8>,
}

/// Draw a page of a PDF, no more than `max_px` pixels on its longer side, on white.
/// Pages are numbered from 1; a number past the end gives the last page.
pub fn render_page(bytes: Vec<u8>, page_number: usize, max_px: f64) -> Result<Picture, String> {
    use hayro::hayro_interpret::InterpreterSettings;
    use hayro::hayro_syntax::Pdf;
    use hayro::vello_cpu::color::palette::css::WHITE;
    use hayro::{render, PixmapSettings, RenderCache, RenderSettings};

    let pdf = Pdf::new(bytes).map_err(|e| format!("It could not be read as a PDF ({e:?})."))?;
    let pages = pdf.pages();
    if pages.is_empty() {
        return Err("The PDF has no pages.".into());
    }
    let page = &pages[page_number.clamp(1, pages.len()) - 1];
    let (width, height) = page.render_dimensions();
    let longer = width.max(height).max(1.0);
    // The picture's sides are 16-bit numbers, and a very large one would only cost memory.
    let scale = (max_px.clamp(64.0, 8000.0) as f32 / longer).min(60000.0 / longer);
    let pixmap = render(
        page,
        &RenderCache::new(),
        &InterpreterSettings::default(),
        &RenderSettings::default(),
        &PixmapSettings { x_scale: scale, y_scale: scale, bg_color: WHITE },
    );
    Ok(Picture { width: pixmap.width().into(), height: pixmap.height().into(), pages: pages.len() as u32, rgba: pixmap.data_as_u8_slice().to_vec() })
}

/// The same for the browser: twelve bytes of header (width, height and page
/// count, each a little-endian u32), then the pixels.
#[wasm_bindgen(js_name = renderPdfPage)]
pub fn render_pdf_page(bytes: Vec<u8>, page_number: usize, max_px: f64) -> Result<Vec<u8>, JsError> {
    let picture = render_page(bytes, page_number, max_px).map_err(|e| JsError::new(&e))?;
    let mut out = Vec::with_capacity(12 + picture.rgba.len());
    for n in [picture.width, picture.height, picture.pages] {
        out.extend(n.to_le_bytes());
    }
    out.extend(picture.rgba);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A one-page PDF, 400 by 200 points: a rectangle and a line from corner to corner, drawn in black.
    fn sample() -> Vec<u8> {
        let stream = "2 w 20 20 360 160 re S 20 20 m 380 180 l S";
        let objects = [
            "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 200] /Contents 4 0 R >>".to_string(),
            format!("<< /Length {} >>\nstream\n{stream}\nendstream", stream.len()),
        ];
        let mut out = String::from("%PDF-1.4\n");
        let mut offsets = vec![];
        for (i, object) in objects.iter().enumerate() {
            offsets.push(out.len());
            out += &format!("{} 0 obj\n{object}\nendobj\n", i + 1);
        }
        let xref = out.len();
        out += &format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1);
        for offset in offsets {
            out += &format!("{offset:010} 00000 n \n");
        }
        out += &format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", objects.len() + 1);
        out.into_bytes()
    }

    #[test]
    fn a_page_is_drawn_to_the_size_asked_with_its_lines_on_white() {
        let picture = render_page(sample(), 1, 800.0).unwrap();
        assert_eq!((picture.width, picture.height, picture.pages), (800, 400, 1));
        let at = |x: u32, y: u32| {
            let i = ((y * picture.width + x) * 4) as usize;
            (picture.rgba[i], picture.rgba[i + 1], picture.rgba[i + 2], picture.rgba[i + 3])
        };
        // White in a corner outside the rectangle; black on its left edge, which is 20 points in (40 pixels).
        assert_eq!(at(5, 5), (255, 255, 255, 255));
        assert!(at(40, 200).0 < 60, "{:?}", at(40, 200));
        // The line runs from bottom left to top right: on it at the middle, off it a quarter of the way down the middle.
        assert!(at(400, 200).0 < 60 && at(400, 100).0 > 200);
    }

    #[test]
    fn what_is_not_a_pdf_is_refused_and_a_page_past_the_end_is_the_last() {
        assert!(render_page(b"hello".to_vec(), 1, 800.0).is_err());
        assert_eq!(render_page(sample(), 9, 200.0).unwrap().pages, 1);
    }
}
