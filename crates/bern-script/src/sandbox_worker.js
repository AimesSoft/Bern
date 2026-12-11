// Only this trusted bridge sees Worker APIs. Guest source is parsed by QuickJS.
let vm;
let ready;
let pending = false;
const encoder = new TextEncoder(), decoder = new TextDecoder();
function string(ptr, len) {
  const bytes = new Uint8Array(vm.memory.buffer);
  const end = len === undefined ? bytes.indexOf(0,ptr) : ptr+len;
  return decoder.decode(bytes.subarray(ptr,end));
}
function withText(text, fn) {
  const data=encoder.encode(text), p=vm.malloc(data.length+1);
  if (!p) throw Error("Sandbox memory exhausted");
  try {
    const bytes=new Uint8Array(vm.memory.buffer); bytes.set(data,p);bytes[p+data.length]=0;
    return fn(p,data.length);
  } finally {vm.free(p);}
}
function result(status) {
  pending = status === 2;
  if (pending) return;
  const p=vm.sandbox_result();
  if (status !== 0) throw Error(p ? string(p) : "QuickJS error");
  postMessage({value:p ? string(p) : "null"});
}
async function start({wasm,bootstrap}) {
  // No filesystem, sockets, environment or process handles are supplied.
  const denied=()=>76;
  const wasi={random_get:(p,n)=>{crypto.getRandomValues(new Uint8Array(vm.memory.buffer,p,n));return 0;},clock_time_get:(_,precision,p)=>{new DataView(vm.memory.buffer).setBigUint64(p,BigInt(Date.now())*1000000n,true);return 0;},fd_close:denied,fd_write:denied,fd_seek:denied,fd_fdstat_get:denied,proc_exit:()=>{throw Error("Interpreter aborted");}};
  const imports={wasi_snapshot_preview1:wasi,bern:{cli:(id,p,n)=>postMessage({cli:id,input:string(p,n)})}};
  vm=(await WebAssembly.instantiate(wasm,imports)).instance.exports;
  vm._initialize?.();
  if (withText(bootstrap,(p,n)=>vm.sandbox_start(p,n))) throw Error("QuickJS initialization failed");
}
onmessage=async ({data})=>{
  try{
    if(data.wasm){ready=start(data);await ready;return;}
    await ready;
    if(data.reply!==undefined){
      const err=data.result.Err;
      withText(JSON.stringify(data.result.Ok??null),(p,n)=>withText(err?.code??"",code=>withText(err?.message??"",msg=>vm.sandbox_reply(data.reply,err?0:1,p,n,code,msg))));
      if(pending) result(vm.sandbox_poll());
    }else{result(withText(data.source,(p,n)=>vm.sandbox_eval(p,n,data.module?1:0)));}
  }catch(e){postMessage({error:String(e)});}
};
