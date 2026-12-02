export function contrastRatio(first: string, second: string) {
  function luminance(hex: string) {
    if (!/^#[\da-f]{6}$/i.test(hex))
      throw new Error('Enter a six-digit hex colour.')
    const channels = [1, 3, 5].map((offset) => {
      const c = parseInt(hex.slice(offset, offset + 2), 16) / 255
      return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4
    })
    return channels[0] * 0.2126 + channels[1] * 0.7152 + channels[2] * 0.0722
  }
  const a = luminance(first),
    b = luminance(second)
  return (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05)
}

export function numberBases(input: string, radix: number) {
  const digits = input.trim().replace(/^[+-]/, '').toLowerCase()
  const alphabet = '0123456789abcdef'.slice(0, radix)
  if (
    ![2, 8, 10, 16].includes(radix) ||
    !digits ||
    digits.length > 512 ||
    [...digits].some((c) => !alphabet.includes(c))
  ) {
    throw new Error('Enter up to 512 digits in the selected base.')
  }
  let value = 0n
  for (const digit of digits)
    value = value * BigInt(radix) + BigInt(alphabet.indexOf(digit))
  if (input.trim().startsWith('-')) value = -value
  return [2, 8, 10, 16].map((base) => value.toString(base).toUpperCase())
}

export function typeSize(input: string, root: string, toRem: boolean) {
  const size = Number(input),
    base = Number(root)
  if (
    !input.trim() ||
    !Number.isFinite(size) ||
    size < 0 ||
    !Number.isFinite(base) ||
    base <= 0
  ) {
    throw new Error('Enter a nonnegative size and a positive root size.')
  }
  const value = toRem ? size / base : size * base
  if (!Number.isFinite(value))
    throw new Error('Result exceeds the supported range.')
  return Number(value.toPrecision(10)).toString()
}
