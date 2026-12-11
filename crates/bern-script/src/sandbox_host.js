const contexts = new Map();
let sequence = 0;
export function sandbox_create(source, wasm, bootstrap, dispatch) {
  const url = URL.createObjectURL(new Blob([source], {type:"text/javascript"}));
  let worker;
  try { worker = new Worker(url); } finally { URL.revokeObjectURL(url); }
  const id = ++sequence;
  const ctx = {worker, pending:null, error:null};
  contexts.set(id, ctx);
  const fail = error => {
    ctx.error = String(error);
    ctx.pending?.reject(ctx.error);
    ctx.pending = null;
    worker.terminate();
  };
  worker.onerror = event => fail(event.message);
  worker.onmessage = async ({data}) => {
    if (data.cli !== undefined) {
      try {
        const result = JSON.parse(await dispatch(data.input));
        if (contexts.has(id)) worker.postMessage({reply:data.cli,result});
      } catch { if (contexts.has(id)) worker.postMessage({reply:data.cli,result:{Err:{code:"cli_error",message:"Command host stopped"}}}); }
    } else if (data.error !== undefined) {
      fail(data.error);
    } else {
      ctx.pending?.resolve(data.value);
      ctx.pending = null;
    }
  };
  // wasm is a view into Rust memory, postMessage makes an independent copy.
  worker.postMessage({wasm:wasm.slice(),bootstrap});
  return id;
}
export function sandbox_evaluate(id, source, module) {
  return new Promise((resolve,reject) => {
    const ctx = contexts.get(id);
    if (!ctx || ctx.error || ctx.pending) return reject(ctx?.error || "Context unavailable");
    ctx.pending = {resolve,reject};
    ctx.worker.postMessage({source,module});
  });
}
export function sandbox_dispose(id) {
  const ctx = contexts.get(id);
  if (ctx) { contexts.delete(id); ctx.pending?.reject("Context disposed"); ctx.worker.terminate(); }
}
