import { Head } from '$fresh/runtime.ts'
import { TopNav } from '@/islands/TopNav.tsx'
import { PageContainer } from '@/components/PageContainer.tsx'
import { defineApp } from '$fresh/src/server/defines.ts'

export default defineApp((_req, { Component }) => (
  <html>
    <Head>
      <meta name="viewport" content="width=device-width, initial-scale=1.0" />
      <link rel="icon" href="/favicon.ico" />
      <link rel="icon" type="image/svg+xml" sizes="any" href="/favicon.svg" />
      <link rel="apple-touch-icon" sizes="180x180" href="/apple-touch-icon.png" />
      <link rel="manifest" href="/site.webmanifest" />

      {/* https://github.com/picocss/pico - https://cdn.jsdelivr.net/npm/@picocss/pico@2/css/pico.classless.blue.min.css */}
      <link rel="stylesheet" href="/pico.classless.blue.min.css" />
      <link rel="stylesheet" href="/style.css" />

      <script
        data-goatcounter="https://honkytonkin.goatcounter.com/count"
        async
        src="//gc.zgo.at/count.js"
      ></script>
    </Head>

    <body>
      <main>
        <TopNav />
        <PageContainer>
          <Component />
        </PageContainer>
      </main>
    </body>
  </html>
))
