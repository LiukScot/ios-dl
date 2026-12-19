import { expect, it } from 'vitest';

import { clock } from './format';

it('writes a position with hours only from one hour', () => {
  expect([0, 65.9, 3599, 3600, 3665].map(clock)).toEqual(['0:00', '1:05', '59:59', '1:00:00', '1:01:05']);
});
