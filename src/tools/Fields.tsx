import { useState } from 'react'
import type { ReactNode } from 'react'
import { Copy, Check } from 'lucide-react'

export function Result({ compute }: { compute: () => string }) {
  const [feedback, setFeedback] = useState('')
  let value
  try {
    value = compute()
  } catch (error) {
    return (
      <p className="error" role="status">
        {(error as Error).message}
      </p>
    )
  }
  const output = value
  async function copy() {
    try {
      await navigator.clipboard.writeText(output)
      setFeedback('Copied')
    } catch {
      setFeedback('Select the result to copy it manually.')
    }
  }
  return (
    <section className="output">
      <div className="sectionline">
        <h3>Result</h3>
        <button className="minor" onClick={copy}>
          {feedback === 'Copied' ? <Check /> : <Copy />} Copy
        </button>
      </div>
      <pre tabIndex={0}>{output || '—'}</pre>
      <small role="status">{feedback}</small>
    </section>
  )
}

export function Options({
  label,
  value,
  options,
  change,
}: {
  label: string
  value: string
  options: string[]
  change: (v: string) => void
}) {
  return (
    <div className="segments" role="group" aria-label={label}>
      {options.map((v) => (
        <button key={v} aria-pressed={value === v} onClick={() => change(v)}>
          {v}
        </button>
      ))}
    </div>
  )
}

export function Field({
  label,
  children,
}: {
  label: string
  children: ReactNode
}) {
  return (
    <label className="field">
      <span>{label}</span>
      {children}
    </label>
  )
}
