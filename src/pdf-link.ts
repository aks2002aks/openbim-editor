/**
 * Reading a page of a PDF as a picture, to show it under the plan.
 * The reader (pdf.js) is fetched only when a PDF is linked.
 */

import workerUrl from 'pdfjs-dist/build/pdf.worker.min.mjs?url';

/** A page of a PDF as a picture, and how many pages the file has. Pages are numbered from 1. */
export async function readPdfPage(bytes: Uint8Array, pageNumber: number): Promise<{ picture: HTMLImageElement; pages: number; page: number }> {
  const pdfjs = await import('pdfjs-dist');
  pdfjs.GlobalWorkerOptions.workerSrc = workerUrl;
  const task = pdfjs.getDocument({ data: bytes });
  const pdf = await task.promise;
  try {
    const number = Math.min(Math.max(1, Math.round(pageNumber) || 1), pdf.numPages);
    const page = await pdf.getPage(number);
    // Drawn large enough to stay sharp when zoomed into: about 2,400 pixels on its longer side.
    const natural = page.getViewport({ scale: 1 });
    const viewport = page.getViewport({ scale: 2400 / Math.max(natural.width, natural.height) });
    const canvas = document.createElement('canvas');
    canvas.width = Math.ceil(viewport.width);
    canvas.height = Math.ceil(viewport.height);
    await page.render({ canvas, canvasContext: canvas.getContext('2d')!, viewport }).promise;
    const picture = new Image();
    picture.src = canvas.toDataURL('image/png');
    await picture.decode();
    return { picture, pages: pdf.numPages, page: number };
  } finally {
    await task.destroy();
  }
}
