import assert from 'node:assert/strict';
import test from 'node:test';
import { desktopShortcut } from '../src/desktopFullscreen.ts';

const f11 = { key: 'F11' };

test('F11 expands the visible VM desktop and returns to the workspace', () => {
  assert.equal(desktopShortcut(f11, true, false), true);
  assert.equal(desktopShortcut(f11, true, true), false);
});

test('leave other shortcuts, editor keys and ordinary guest input alone', () => {
  assert.equal(desktopShortcut(f11, false, false), undefined);
  for (const event of [{key: 'Escape'}, {key: 'a'}, {...f11, ctrlKey: true}, {...f11, altKey: true}, {...f11, shiftKey: true}, {...f11, metaKey: true}]) {
    assert.equal(desktopShortcut(event, true, true), undefined);
  }
});
