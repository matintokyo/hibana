// Draws one set of pictures away from the page, so the sets are drawn at the same time.

import { SETS } from './pictures.js';

onmessage = ({ data: set }) => {
  const pictures = SETS[set]();
  postMessage(pictures, Object.values(pictures).map(picture => picture.data.buffer));
};
