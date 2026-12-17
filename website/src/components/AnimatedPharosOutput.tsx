'use client'

import { useEffect, useState } from 'react'

const command = '$ npx pharos-cli@latest audit --path ./my-app'

const outputLines = [
  '',
  '┌──────────┬────────────────────┬─────────────────────┬──────────────────────────────────────────────┐',
  '│ Severity │ Package            │ Advisories          │ Fix, per owner                               │',
  '╞══════════╪════════════════════╪═════════════════════╪══════════════════════════════════════════════╡',
  '│ HIGH     │ body-parser@1.20.3 │ GHSA-27r3-jxmh-p828 │ ↑ express (deps): update to >= 5.0.0 (major) │',
  '│          │ safe: >=1.20.9     │ GHSA-v422-hmwv-36x6 │ ↻ karma (dev): refresh lockfile              │',
  '├──────────┼────────────────────┼─────────────────────┼──────────────────────────────────────────────┤',
  '│ MODERATE │ qs@6.13.0          │ GHSA-4mjr-xmp4-gh2g │ ✗ express (deps): override needed            │',
  '│          │ safe: >=6.16.1     │ GHSA-6pq8-jhm2-2vcw │ ✗ karma (dev): override needed               │',
  '│          │                    │ and 3 more          │                                              │',
  '└──────────┴────────────────────┴─────────────────────┴──────────────────────────────────────────────┘',
  '',
  '↑ an owner update pulls in the fix · ↻ a lockfile refresh is enough · ✗ needs an override',
]

const recommendedLine = '2 vulnerable packages · 7 advisories · 1 lockfile'

const severityStyles: Record<string, string> = {
  HIGH: 'text-red-400',
  MODERATE: 'text-amber-300',
}

// Colours the severity words the way the CLI does in a terminal
function OutputLine({ line }: { line: string }) {
  return (
    <>
      {line.split(/(HIGH|MODERATE)/).map((part, index) => (
        <span key={index} className={severityStyles[part]}>
          {part}
        </span>
      ))}
    </>
  )
}

const initialAnimationState = {
  commandLength: 0,
  visibleLineCount: 0,
  showRecommendation: false,
}

function TerminalCursor() {
  return (
    <span
      aria-hidden="true"
      className="ml-0.5 inline-block h-4 w-2 translate-y-0.5 animate-pulse rounded-sm bg-teal-300"
    />
  )
}

export function AnimatedPharosOutput() {
  const [animationState, setAnimationState] = useState(initialAnimationState)

  useEffect(() => {
    let timeoutId: number

    if (window.matchMedia('(prefers-reduced-motion: reduce)').matches) {
      timeoutId = window.setTimeout(() => {
        setAnimationState({
          commandLength: command.length,
          visibleLineCount: outputLines.length,
          showRecommendation: true,
        })
      }, 0)

      return () => {
        window.clearTimeout(timeoutId)
      }
    }

    let commandLength = 0
    let visibleLineCount = 0

    function typeCommand() {
      commandLength += 1
      setAnimationState({
        commandLength,
        visibleLineCount,
        showRecommendation: false,
      })

      if (commandLength < command.length) {
        timeoutId = window.setTimeout(typeCommand, 22)
        return
      }

      timeoutId = window.setTimeout(revealNextLine, 280)
    }

    function revealNextLine() {
      visibleLineCount += 1
      setAnimationState({
        commandLength,
        visibleLineCount,
        showRecommendation: false,
      })

      if (visibleLineCount < outputLines.length) {
        timeoutId = window.setTimeout(revealNextLine, 150)
        return
      }

      timeoutId = window.setTimeout(() => {
        setAnimationState({
          commandLength,
          visibleLineCount,
          showRecommendation: true,
        })
      }, 220)
    }

    timeoutId = window.setTimeout(typeCommand, 360)

    return () => {
      window.clearTimeout(timeoutId)
    }
  }, [])

  const commandText = command.slice(0, animationState.commandLength)
  const visibleLines = outputLines.slice(0, animationState.visibleLineCount)
  const isTypingCommand = animationState.commandLength < command.length
  const isRevealingOutput =
    animationState.commandLength === command.length &&
    animationState.visibleLineCount < outputLines.length

  return (
    <pre
      aria-label={`${command}\n${outputLines.join('\n')}\n${recommendedLine}`}
      className="min-h-[23rem] overflow-x-auto px-5 pt-3 pb-5 font-mono text-[13px] leading-5 text-slate-200"
    >
      <span className="text-slate-100">{commandText}</span>
      {isTypingCommand && <TerminalCursor />}
      {'\n'}
      {visibleLines.map((line, index) => (
        <span
          key={`${index}-${line}`}
          className="block animate-[terminal-line_180ms_ease-out_both]"
        >
          {line ? <OutputLine line={line} /> : '\u00a0'}
        </span>
      ))}
      {isRevealingOutput && <TerminalCursor />}
      {animationState.showRecommendation && (
        <span className="block animate-[terminal-line_220ms_ease-out_both] text-amber-300">
          {recommendedLine}
        </span>
      )}
    </pre>
  )
}
