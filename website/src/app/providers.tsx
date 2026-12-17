'use client'

import { ThemeProvider } from 'next-themes'

import { Analytics } from '@/components/Analytics'

export function Providers({ children }: { children: React.ReactNode }) {
  return (
    <ThemeProvider
      attribute="class"
      defaultTheme="dark"
      disableTransitionOnChange
    >
      {children}
      <Analytics />
    </ThemeProvider>
  )
}
