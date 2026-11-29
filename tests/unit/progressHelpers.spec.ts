import { describe, expect, it } from 'vitest';
import { capitalizeFirstLetter } from '../../src/helpers/progress.ts';

describe('capitalizeFirstLetter', () => {
  it('capitalizes the first letter', () => {
    expect(capitalizeFirstLetter('downloading')).toBe('Downloading');
  });

  it('returns an empty string for undefined', () => {
    expect(capitalizeFirstLetter(undefined)).toBe('');
  });
});
