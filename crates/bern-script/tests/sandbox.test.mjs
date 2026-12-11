import test from 'node:test';
import assert from 'node:assert/strict';
import {readFile} from 'node:fs/promises';

const modulePath = process.env.PLAYWRIGHT_MODULE;
test('browser automation executes inside QuickJS and only reaches the injected CLI', {skip: !modulePath}, async () => {
  const {chromium} = await import(modulePath);
  const browser = await chromium.launch();
  try {
    const page = await browser.newPage();
    const src = new URL('../src/', import.meta.url);
    await page.route('http://localhost/**', async route => {
      const name = new URL(route.request().url()).pathname.slice(1);
      if (!name) return route.fulfill({contentType:'text/html',body:'<!doctype html>'});
      const data = await readFile(new URL(name,src));
      await route.fulfill({contentType:name.endsWith('.wasm')?'application/wasm':'text/javascript',body:data});
    });
    await page.goto('http://localhost/');
    const values = await page.evaluate(async () => {
      const host = await import('/sandbox_host.js');
      const source = await (await fetch('/sandbox_worker.js')).text();
      const wasm = new Uint8Array(await (await fetch('/sandbox.wasm')).arrayBuffer());
      const bootstrap = await (await fetch('/native_bootstrap.js')).text();
      const id = host.sandbox_create(source,wasm,bootstrap,async data => JSON.stringify({Ok:JSON.parse(data).line}));
      try {
        await host.sandbox_evaluate(id,"export async function run(){return [typeof fetch,typeof globalThis.postMessage,typeof process,await bern.cli('state')]}",true);
        return JSON.parse(await host.sandbox_evaluate(id,'__bernPluginRun({})',false));
      } finally {host.sandbox_dispose(id);}
    });
    assert.deepEqual(values,['undefined','undefined','undefined','state']);
  } finally {await browser.close();}
});
