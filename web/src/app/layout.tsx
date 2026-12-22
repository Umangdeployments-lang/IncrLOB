import type { Metadata, Viewport } from 'next'
import { Space_Grotesk, JetBrains_Mono } from 'next/font/google'
import './globals.css'

const spaceGrotesk = Space_Grotesk({
  subsets: ['latin'],
  variable: '--font-space-grotesk',
  display: 'swap',
  weight: ['300', '400', '500', '600', '700'],
})

const jetbrainsMono = JetBrains_Mono({
  subsets: ['latin'],
  variable: '--font-jetbrains-mono',
  display: 'swap',
  weight: ['400', '500', '600', '700'],
})

export const metadata: Metadata = {
  title: {
    default: 'IncrLOB | Zero-Allocation Incremental Feature Compiler',
    template: '%s | IncrLOB',
  },
  description: 'Sub-microsecond L3 order book feature computation with zero heap allocations. Real-time telemetry, deterministic replay, and Python DSL.',
  keywords: ['trading', 'order-book', 'low-latency', 'Rust', 'WebAssembly', 'financial-technology'],
  authors: [{ name: 'IncrLOB Contributors' }],
  creator: 'IncrLOB',
  publisher: 'IncrLOB',
  robots: 'index, follow',
  openGraph: {
    type: 'website',
    locale: 'en_US',
    url: 'https://incrlob.io',
    siteName: 'IncrLOB',
    title: 'IncrLOB | Zero-Allocation Incremental Feature Compiler',
    description: 'Sub-microsecond L3 order book feature computation with zero heap allocations.',
    images: [
      {
        url: '/og-image.png',
        width: 1200,
        height: 630,
        alt: 'IncrLOB Dashboard',
      },
    ],
  },
  twitter: {
    card: 'summary_large_image',
    title: 'IncrLOB',
    description: 'Sub-microsecond L3 order book feature computation',
    images: ['/og-image.png'],
  },
  verification: {
    other: {
      'vercel': 'verified',
    },
  },
}

export const viewport: Viewport = {
  themeColor: [
    { media: '(prefers-color-scheme: dark)', color: '#080a0f' },
    { media: '(prefers-color-scheme: light)', color: '#ffffff' },
  ],
  colorScheme: 'dark',
  width: 'device-width',
  initialScale: 1,
  maximumScale: 5,
}

export default function RootLayout({
  children,
}: {
  children: React.ReactNode
}) {
  return (
    <html
      lang="en"
      className={`${spaceGrotesk.variable} ${jetbrainsMono.variable} antialiased`}
      suppressHydrationWarning
    >
      <head>
        <link rel="preconnect" href="https://fonts.googleapis.com" />
        <link rel="preconnect" href="https://fonts.gstatic.com" crossOrigin="anonymous" />
        <link rel="icon" type="image/svg+xml" href="/favicon.svg" />
        <link rel="apple-touch-icon" href="/apple-touch-icon.png" />
        <link rel="manifest" href="/manifest.json" />
      </head>
      <body className="min-h-screen bg-[var(--bg-primary)] text-[var(--text-primary)] grid-pattern noise-overlay relative">
        <div className="fixed inset-0 pointer-events-none overflow-hidden" aria-hidden="true">
          <div className="absolute top-0 left-1/4 w-[600px] h-[600px] -translate-x-1/2 -translate-y-1/2 rounded-full bg-[var(--accent-primary)] opacity-[0.015] blur-[120px]" />
          <div className="absolute bottom-0 right-1/4 w-[500px] h-[500px] translate-x-1/2 translate-y-1/2 rounded-full bg-[var(--accent-secondary)] opacity-[0.01] blur-[100px]" />
        </div>
        {children}
      </body>
    </html>
  )
}