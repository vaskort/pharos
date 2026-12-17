'use client'

import { useEffect, useState } from 'react'
import Script from 'next/script'
import { usePathname } from 'next/navigation'

declare global {
  interface Window {
    goatcounter?: {
      count: (vars?: { path?: string; title?: string; event?: boolean }) => void
      bind_events: () => void
    }
  }
}

const endpoint = 'https://vaskort.goatcounter.com/count'

// GoatCounter only counts a full page load on its own. The site navigates
// client side, so the automatic count is switched off and every route change
// is counted here instead.
export function Analytics() {
  let pathname = usePathname()
  let [isLoaded, setIsLoaded] = useState(false)

  useEffect(() => {
    if (!isLoaded || !window.goatcounter) {
      return
    }

    if (document.querySelector('[data-not-found]')) {
      window.goatcounter.count({
        path: `404 ${pathname}`,
        title: 'Page not found',
        event: true,
      })
    } else {
      window.goatcounter.count({ path: pathname })
    }

    // Picks up `data-goatcounter-click` elements rendered by the new page
    window.goatcounter.bind_events()
  }, [pathname, isLoaded])

  if (process.env.NODE_ENV !== 'production') {
    return null
  }

  return (
    <Script
      src="https://gc.zgo.at/count.js"
      data-goatcounter={endpoint}
      data-goatcounter-settings='{"no_onload": true}'
      strategy="afterInteractive"
      onLoad={() => setIsLoaded(true)}
    />
  )
}
