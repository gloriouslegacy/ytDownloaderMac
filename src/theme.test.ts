import { describe, expect, it } from 'vitest';
import { resolveTheme } from './theme';

describe('T11.1 resolveTheme', () => {
  it.each([
    ['system', true, 'dark'],
    ['system', false, 'light'],
    ['light', true, 'light'],
    ['light', false, 'light'],
    ['dark', true, 'dark'],
    ['dark', false, 'dark'],
    ['blue', true, 'dark'],
    ['blue', false, 'light'],
    ['', false, 'light'],
  ])('%s + systemDark=%s → %s', (setting, systemDark, expected) => {
    expect(resolveTheme(setting, systemDark)).toBe(expected);
  });
});
