/**
 * Reading a page of a PDF as a picture, to show it under the plan.
 *
 * The page is drawn by the editor's own Rust reader (the `hayro` crate,
 * compiled to WebAssembly). It is a module of its own, several megabytes,
 * fetched the first time a PDF is linked.
 */

/** A page of a PDF as a picture, and how many pages the file has. Pages are numbered from 1. */
export async function readPdfPage(bytes: Uint8Array, pageNumber: number): Promise<{ picture: HTMLImageElement; pages: number; page: number }> {
  const reader = await import('../core/pkg-pdf/bim_pdf.js');
  await reader.default();
  const wanted = Math.max(1, Math.round(pageNumber) || 1);
  // About 2,400 pixels on its longer side: sharp enough to zoom into.
  const out = reader.renderPdfPage(bytes, wanted, 2400);
  const header = new DataView(out.buffer, out.byteOffset, 12);
  const [width, height, pages] = [header.getUint32(0, true), header.getUint32(4, true), header.getUint32(8, true)];
  const canvas = document.createElement('canvas');
  canvas.width = width;
  canvas.height = height;
  canvas.getContext('2d')!.putImageData(new ImageData(new Uint8ClampedArray(out.subarray(12)), width, height), 0, 0);
  const picture = new Image();
  picture.src = canvas.toDataURL('image/png');
  await picture.decode();
  return { picture, pages, page: Math.min(wanted, pages) };
}
