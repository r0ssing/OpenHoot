import { copyFileSync, mkdirSync } from 'node:fs';

mkdirSync(new URL('../public/', import.meta.url), { recursive: true });
copyFileSync(
  new URL('../../mascot.png', import.meta.url),
  new URL('../public/mascot.png', import.meta.url),
);
