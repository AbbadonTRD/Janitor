import { createFixture } from './fixture.ts';
import { createReal } from './real.ts';
import type { Bridge } from './types.ts';

export const bridge: Bridge = import.meta.env.MODE === 'fixture' ? createFixture() : createReal();
