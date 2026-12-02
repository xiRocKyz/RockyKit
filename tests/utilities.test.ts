import test from 'node:test'
import assert from 'node:assert/strict'
import { contrastRatio, numberBases, typeSize } from '../src/tools/math'
import { codec, formatJson, statistics } from '../src/tools/text'
import { matches } from '../src/search'
import { readFileSync } from 'node:fs'

test('WCAG luminance extremes, symmetry and the sRGB linear segment', () => {
  assert.equal(contrastRatio('#000000', '#ffffff'), 21)
  assert.equal(contrastRatio('#112233', '#112233'), 1)
  assert.equal(
    contrastRatio('#cccccc', '#102030'),
    contrastRatio('#102030', '#cccccc'),
  )
  assert.ok(
    Math.abs(
      contrastRatio('#0a0a0a', '#000000') - (1 + 10 / 255 / 12.92 / 0.05),
    ) < 1e-12,
  )
  assert.throws(() => contrastRatio('#gg0000', '#ffffff'))
})
test('integer conversion retains precision and sign and rejects bad source digits', () => {
  assert.deepEqual(numberBases('-FF', 16), ['-11111111', '-377', '-255', '-FF'])
  assert.equal(numberBases('9007199254740993', 10)[3], '20000000000001')
  for (const v of ['', '2', '1.0', '1'.repeat(513)])
    assert.throws(() => numberBases(v, 2))
})
test('type scale handles both directions, decimals and invalid roots', () => {
  assert.equal(typeSize('24', '16', true), '1.5')
  assert.equal(typeSize('1.5', '16', false), '24')
  assert.equal(typeSize('0', '16', true), '0')
  for (const base of ['', '0', '-1', 'Infinity'])
    assert.throws(() => typeSize('16', base, true))
})
test('text statistics count whitespace-separated words, Unicode code points and mixed newlines', () => {
  assert.deepEqual(statistics('  Hi 🌋\r\n'), {
    Words: 2,
    Characters: 8,
    Lines: 2,
    'UTF-8 bytes': 11,
  })
  assert.equal(statistics('').Lines, 0)
  assert.equal(statistics('  ').Words, 0)
})
test('Base64 round trips Unicode including a leading BOM and rejects invalid UTF-8', () => {
  const sample = '\ufeffمرحبا 🌋'
  assert.equal(codec(codec(sample, true), false), sample)
  assert.equal(codec('hello', true), 'aGVsbG8=')
  assert.throws(() => codec('/w==', false))
  assert.throws(() => codec('@', false))
})
test('JSON retains numeric lexemes, duplicate keys and punctuated strings', () => {
  const source = '{"a":9007199254740993,"a":"x, : { }","b":[{},[1e+03]]}'
  const indented = formatJson(source, false)
  assert.ok(indented.includes('\n  "a": 9007199254740993'))
  assert.equal(formatJson(indented, true), source)
  for (const input of ['[1,]', '', '1 2'])
    assert.throws(() => formatJson(input, false))
})
test('resource limits cover text sizes, JSON nesting and expanded output', () => {
  for (const fn of [
    statistics,
    (s: string) => codec(s, true),
    (s: string) => formatJson(s, false),
  ])
    assert.throws(() => fn('x'.repeat(65537)))
  assert.throws(
    () => formatJson('['.repeat(129) + ']'.repeat(129), false),
    /nesting/,
  )
  assert.throws(
    () =>
      formatJson(
        '['.repeat(100) + '0,'.repeat(3000) + '0' + ']'.repeat(100),
        false,
      ),
    /output/,
  )
})
test('fuzzy search handles multiple terms and preserves character order', () => {
  assert.ok(matches('cntr WC', 'Contrast meter WCAG'))
  assert.ok(!matches('xyz', 'Contrast meter'))
})
test('display branding matches the native package and window', () => {
  const load = (path: string) =>
    JSON.parse(readFileSync(new URL(path, import.meta.url), 'utf8'))
  const pkg = load('../package.json'),
    native = load('../src-tauri/tauri.conf.json')
  assert.equal(native.productName, pkg.displayName)
  assert.equal(native.app.windows[0].title, pkg.displayName)
})
