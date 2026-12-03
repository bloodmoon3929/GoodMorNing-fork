import {readFileSync} from 'node:fs';
import vm from 'node:vm';
import assert from 'node:assert/strict';
import test from 'node:test';

const source = readFileSync(new URL('../../frontend/web/auth/callback.js', import.meta.url), 'utf8');
async function callback(returnTo, signup = false) {
  const stored = new Map([['goodmorning-oauth', JSON.stringify({provider:'google', state:'test-state', verifier:'test-verifier', server:'https://api.example', expires:Date.now()+60000, returnTo})]]);
  let destination;
  const nodes = {status:{textContent:''},home:{}};
  const context = vm.createContext({URL,URLSearchParams,Date,JSON,Error,AbortSignal,
    location:{search:'?state=test-state&code=temporary',pathname:'/GoodMorNing/auth/google.html',href:'https://app.example/GoodMorNing/auth/google.html',replace:value=>{destination=value;}},
    history:{replaceState(){}},document:{getElementById:id=>nodes[id]},
    sessionStorage:{getItem:key=>stored.get(key),setItem:(k,v)=>stored.set(k,v),removeItem:key=>stored.delete(key)},localStorage:{getItem:()=>null,removeItem(){}},
    fetch:async()=>({ok:true,json:async()=>signup?{signup_token:'x'.repeat(43),expires_in:600}:{token:'member.'+'x'.repeat(43)}})
  });
  await vm.runInContext(source,context);
  assert.equal(nodes.status.textContent,'');
  return destination;
}
test('catalog login returns to a fixed same-site management page',async()=>assert.equal(await callback('catalog'),'https://app.example/GoodMorNing/admin/products.html'));
test('normal login still returns home',async()=>assert.equal(await callback(undefined),'https://app.example/GoodMorNing/'));
test('arbitrary return URLs cannot redirect outside the app',async()=>assert.equal(await callback('https://evil.example/'),'https://app.example/GoodMorNing/'));
test('new member still completes onboarding in the app',async()=>assert.equal(await callback('catalog',true),'https://app.example/GoodMorNing/'));
for (const file of ['admin/index.html','admin/products.html']) {
  test(`${file} scripts parse`,()=>{
    const html=readFileSync(new URL('../../frontend/web/'+file,import.meta.url),'utf8');
    for(const match of html.matchAll(/<script>([\s\S]*?)<\/script>/g)) new vm.Script(match[1]);
  });
}
