import test from 'node:test';
import assert from 'node:assert/strict';
import { TerminalInput } from '../src/terminalInput.ts';

function route(...chunks) {
  const input = new TerminalInput();
  const result = { send: '', run: [] };
  for (const chunk of chunks) {
    for (const { type, text } of input.accept(chunk)) {
      if (type === 'send') result.send += text;
      if (type === 'run') result.run.push(text);
    }
  }
  return result;
}

test('local commands leave no bytes in the serial console or PowerShell', () => {
  assert.deepEqual(route(...'$udo provision\r', 'whoami\r'), { send: 'whoami\r', run: ['$udo provision'] });
});
test('edit and cancel local input without affecting the shell', () => {
  assert.deepEqual(route('$udo vm z\x7fa\r', '$udo halt\x03', '$udo\r'), { send: '', run: ['$udo vm a', '$udo'] });
});
test('ordinary variables, shell arguments and control sequences pass through', () => {
  const shell = '$udoVar\r$HOME\rprint $udo help\r\x1b[A\r\x03';
  assert.deepEqual(route(...shell), { send: shell, run: [] });
});
test('pasted commands run once across CRLF and bracketed paste', () => {
  assert.deepEqual(route('$udo ls\r\n', '\x1b[200~$udo hardware\x1b[201~', '\r'), { send: '', run: ['$udo ls', '$udo hardware'] });
});
