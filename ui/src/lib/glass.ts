const EDGE = 24;
const STRENGTH = 90;
const BLUR = 7;
const RADIUS = 12;
const CALM = 140;

/** Glass that bends what lies below at its edge. Red and green in the map say how far each point moves. */
function map(width: number, height: number): string {
  const canvas = document.createElement('canvas');
  canvas.width = width;
  canvas.height = height;
  const pen = canvas.getContext('2d')!;
  const image = pen.createImageData(width, height);
  for (let y = 0, o = 0; y < height; y++)
    for (let x = 0; x < width; x++, o += 4) {
      const [px, py] = [x + 0.5 - width / 2, y + 0.5 - height / 2];
      const [qx, qy] = [Math.abs(px) - width / 2 + RADIUS, Math.abs(py) - height / 2 + RADIUS];
      const [ax, ay] = [Math.max(qx, 0), Math.max(qy, 0)];
      const corner = Math.hypot(ax, ay);
      const depth = Math.max(0, 1 + (Math.min(Math.max(qx, qy), 0) + corner - RADIUS) / EDGE);
      const push = depth * depth * 127;
      const [nx, ny] = corner > 0 ? [(ax / corner) * Math.sign(px), (ay / corner) * Math.sign(py)] : qx > qy ? [Math.sign(px), 0] : [0, Math.sign(py)];
      image.data.set([128 - nx * push, 128 - ny * push, 128, 255], o);
    }
  pen.putImageData(image, 0, 0);
  return canvas.toDataURL();
}

/** Attachment: keeps the glass in step with the size of the element. */
export function glass(element: HTMLElement): () => void {
  const holder = document.createElement('div');
  holder.style.cssText = 'position:absolute;width:0;height:0;overflow:hidden';
  document.body.append(holder);
  let timer = 0;
  const draw = () => {
    const [width, height] = [element.offsetWidth, element.offsetHeight];
    if (width < 2 || height < 2) return;
    const box = `x="0" y="0" width="${width}" height="${height}"`;
    // Only numbers and the picture from above go into this markup.
    holder.innerHTML = `<svg aria-hidden="true"><filter id="glass" ${box} filterUnits="userSpaceOnUse" primitiveUnits="userSpaceOnUse" color-interpolation-filters="sRGB"><feImage href="${map(width, height)}" ${box} result="map"/><feGaussianBlur in="SourceGraphic" stdDeviation="${BLUR}" result="soft"/><feDisplacementMap in="soft" in2="map" scale="${STRENGTH}" xChannelSelector="R" yChannelSelector="G"/></filter></svg>`;
    element.style.backdropFilter = 'url(#glass) saturate(1.4)';
  };
  // While the size changes the plain blur of the style sheet does the job.
  const root = document.documentElement.style;
  const observer = new ResizeObserver(() => {
    // The list below keeps exactly this much free at its end.
    root.setProperty('--panel', `${element.offsetHeight}px`);
    element.style.backdropFilter = '';
    clearTimeout(timer);
    timer = window.setTimeout(draw, CALM);
  });
  observer.observe(element);
  return () => {
    observer.disconnect();
    root.removeProperty('--panel');
    clearTimeout(timer);
    element.style.backdropFilter = '';
    holder.remove();
  };
}
