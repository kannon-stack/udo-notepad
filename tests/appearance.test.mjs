import test from 'node:test';
import assert from 'node:assert/strict';
import {
  DEFAULT_APPEARANCE,
  STORAGE_KEY,
  THEMES,
  clampFontSize,
  loadAppearance,
  normalizeAppearance,
  saveAppearance,
} from '../src/appearance.ts';

test('ships at least five named themes', () => {
  assert.ok(THEMES.length >= 5);
  assert.equal(new Set(THEMES.map((theme) => theme.id)).size, THEMES.length);
});

test('invalid stored settings fall back to defaults', () => {
  assert.deepEqual(normalizeAppearance(null), DEFAULT_APPEARANCE);
  assert.deepEqual(normalizeAppearance({ theme: 'nope', font: 'wingdings', fontSize: 99, uiFont: 'comic' }), {
    ...DEFAULT_APPEARANCE,
    fontSize: 24,
  });
  assert.equal(clampFontSize('12.6'), 13);
  assert.equal(clampFontSize('nope'), DEFAULT_APPEARANCE.fontSize);
});

test('appearance round-trips through storage', () => {
  const store = new Map();
  const storage = {
    getItem: (key) => store.get(key) ?? null,
    setItem: (key, value) => { store.set(key, value); },
  };
  saveAppearance({ theme: 'nord', font: 'consolas', fontSize: 16, uiFont: 'system' }, storage);
  assert.equal(store.get(STORAGE_KEY).includes('nord'), true);
  assert.deepEqual(loadAppearance(storage), {
    theme: 'nord',
    font: 'consolas',
    fontSize: 16,
    uiFont: 'system',
  });
});
