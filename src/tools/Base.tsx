import { useState } from 'react'
import { Field, Result } from './Fields'
import { numberBases } from './math'
const names = ['Binary', 'Octal', 'Decimal', 'Hexadecimal']
export default function Base() {
  const [input, setInput] = useState('255'),
    [base, setBase] = useState(10)
  return (
    <div className="workgrid">
      <section>
        <Field label="Source base">
          <select
            value={base}
            onChange={(e) => setBase(Number(e.target.value))}
          >
            {[2, 8, 10, 16].map((v, i) => (
              <option key={v} value={v}>
                {names[i]}
              </option>
            ))}
          </select>
        </Field>
        <Field label="Integer">
          <input
            maxLength={513}
            value={input}
            onChange={(e) => setInput(e.target.value)}
          />
        </Field>
      </section>
      <Result
        key={base + ':' + input}
        compute={() =>
          numberBases(input, base)
            .map((v, i) => names[i] + '  ' + v)
            .join('\n')
        }
      />
    </div>
  )
}
