/** Every current browser has canvases of this size, phones too. */
const MAX_PIXELS_PER_AXIS = 4096;

function encode(canvas) {
  return new Promise((resolve, reject) => {
    canvas.toBlob((blob) => {
      if (blob === null) reject(new Error(`the browser made no PNG of ${canvas.width} × ${canvas.height} pixels`));
      else resolve(blob);
    }, "image/png");
  });
}

/** Draws an SVG that has its fonts in it. A picture that would be too large is made smaller, in proportion. */
export async function drawPng(svg, scale) {
  if (!(scale > 0 && Number.isFinite(scale))) throw new Error(`the scale of a PNG must be above 0, not ${scale}`);
  const image = new Image();
  image.src = URL.createObjectURL(new Blob([svg], { type: "image/svg+xml" }));
  try {
    await image.decode();
    const [, width, height] = /<svg[^>]* width="([\d.]+)"[^>]* height="([\d.]+)"/.exec(svg)?.map(Number)
      ?? [0, image.naturalWidth, image.naturalHeight];
    const fitting = Math.min(scale, MAX_PIXELS_PER_AXIS / width, MAX_PIXELS_PER_AXIS / height);
    const canvas = document.createElement("canvas");
    canvas.width = Math.min(MAX_PIXELS_PER_AXIS, Math.max(1, Math.ceil(width * fitting)));
    canvas.height = Math.min(MAX_PIXELS_PER_AXIS, Math.max(1, Math.ceil(height * fitting)));
    canvas.getContext("2d").drawImage(image, 0, 0, width * fitting, height * fitting);
    return new Uint8Array(await (await encode(canvas)).arrayBuffer());
  } finally {
    URL.revokeObjectURL(image.src);
  }
}
