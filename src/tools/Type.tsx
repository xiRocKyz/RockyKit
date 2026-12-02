import { useState } from 'react'
import { Field, Options, Result } from './Fields'
import { typeSize } from './math'
export default function Type() {
  const [size, setSize] = useState('24'),
    [root, setRoot] = useState('16'),
    [mode, setMode] = useState('px → rem')
  const toRem = mode === 'px → rem'
  return (
    <div className="workgrid">
      <section>
        <Options
          label="Conversion"
          value={mode}
          options={['px → rem', 'rem → px']}
          change={setMode}
        />
        <Field label={'Size (' + (toRem ? 'px' : 'rem') + ')'}>
          <input
            type="number"
            min="0"
            value={size}
            onChange={(e) => setSize(e.target.value)}
          />
        </Field>
        <Field label="Root font size (px)">
          <input
            type="number"
            min="0"
            value={root}
            onChange={(e) => setRoot(e.target.value)}
          />
        </Field>
      </section>
      <Result
        key={[mode, size, root].join('/')}
        compute={() => typeSize(size, root, toRem) + (toRem ? ' rem' : ' px')}
      />
    </div>
  )
}
