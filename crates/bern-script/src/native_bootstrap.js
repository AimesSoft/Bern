((nativeStart) => {
  const pending = new Map();
  let nextId = 1;

  function makeCliError(code, message) {
    const err = new Error(message || code || "cli error");
    err.code = code || "cli_error";
    return err;
  }

  function parseCliArgs(args) {
    const first = args.length > 0 ? args[0] : undefined;
    if (typeof first === "string") {
      const second = args.length > 1 ? args[1] : undefined;
      if (second === undefined || second === null) {
        return { kind: "line", line: first };
      }
      if (typeof second !== "object" || Array.isArray(second)) {
        throw makeCliError(
          "invalid_params",
          "second argument to bern.cli must be a parameter object"
        );
      }
      let params;
      try {
        params = JSON.parse(JSON.stringify(second));
      } catch (e) {
        throw makeCliError("invalid_params", String(e));
      }
      if (!params || typeof params !== "object" || Array.isArray(params)) {
        throw makeCliError(
          "invalid_params",
          "second argument to bern.cli must be a plain JSON object"
        );
      }
      const third = args.length > 2 ? args[2] : undefined;
      let session = null;
      if (third === undefined || third === null) {
        session = null;
      } else if (typeof third === "string") {
        session = third.length > 0 ? third : null;
      } else if (typeof third === "object" && !Array.isArray(third)) {
        let opts;
        try {
          opts = JSON.parse(JSON.stringify(third));
        } catch (e) {
          throw makeCliError("invalid_params", String(e));
        }
        if (!opts || typeof opts !== "object" || Array.isArray(opts)) {
          throw makeCliError(
            "invalid_params",
            "third argument to bern.cli must be an options object or session id"
          );
        }
        if (opts.session === undefined || opts.session === null) {
          session = null;
        } else if (typeof opts.session === "string") {
          session = opts.session.length > 0 ? opts.session : null;
        } else {
          throw makeCliError(
            "invalid_params",
            "options.session must be a string"
          );
        }
      } else {
        throw makeCliError(
          "invalid_params",
          "third argument to bern.cli must be an options object or session id"
        );
      }
      return { kind: "command", target: first, params, session };
    }

    if (Array.isArray(first)) {
      const second = args.length > 1 ? args[1] : undefined;
      if (second !== undefined && second !== null) {
        throw makeCliError(
          "invalid_params",
          "array form of bern.cli does not take a second argument"
        );
      }
      let items;
      try {
        items = JSON.parse(JSON.stringify(first));
      } catch (e) {
        throw makeCliError("invalid_params", String(e));
      }
      if (!Array.isArray(items)) {
        throw makeCliError(
          "invalid_params",
          "bern.cli argument list must be an array"
        );
      }
      const parsed = [];
      for (let i = 0; i < items.length; i++) {
        const item = items[i];
        if (typeof item === "string") {
          parsed.push(item);
        } else if (typeof item === "number" || typeof item === "boolean") {
          parsed.push(String(item));
        } else {
          throw makeCliError(
            "invalid_params",
            "bern.cli argument array elements must be strings, numbers or booleans"
          );
        }
      }
      return { kind: "args", args: parsed };
    }

    if (first && typeof first === "object") {
      const second = args.length > 1 ? args[1] : undefined;
      if (second !== undefined && second !== null) {
        throw makeCliError(
          "invalid_params",
          "object form of bern.cli does not take a second argument"
        );
      }
      const spec =
        first.target === undefined && first.command !== undefined
          ? first.command
          : first;
      if (typeof spec === "string") {
        return { kind: "line", line: spec };
      }
      if (spec && typeof spec === "object" && !Array.isArray(spec) && typeof spec.target === "string") {
        let params = {};
        if (spec.params !== undefined && spec.params !== null) {
          if (typeof spec.params !== "object" || Array.isArray(spec.params)) {
            throw makeCliError(
              "invalid_params",
              "command.params must be a parameter object"
            );
          }
          try {
            params = JSON.parse(JSON.stringify(spec.params));
          } catch (e) {
            throw makeCliError("invalid_params", String(e));
          }
          if (!params || typeof params !== "object" || Array.isArray(params)) {
            throw makeCliError(
              "invalid_params",
              "command.params must be a plain JSON object"
            );
          }
        }
        let session = null;
        if (spec.session !== undefined && spec.session !== null) {
          if (typeof spec.session !== "string") {
            throw makeCliError("invalid_params", "command.session must be a string");
          }
          session = spec.session.length > 0 ? spec.session : null;
        }
        return { kind: "command", target: spec.target, params, session };
      }
    }

    throw makeCliError(
      "invalid_params",
      "bern.cli expects a command string, argument array, or {target, params} object"
    );
  }

  const bernObj = Object.freeze({
    cli(...args) {
      let input;
      try {
        input = parseCliArgs(args);
      } catch (err) {
        return Promise.reject(err);
      }
      const callId = nextId++;
      return new Promise((resolve, reject) => {
        pending.set(callId, { resolve, reject });
        const startErr = nativeStart(callId, JSON.stringify(input));
        if (startErr) {
          pending.delete(callId);
          let parsed;
          try {
            parsed = JSON.parse(startErr);
          } catch (_) {
            parsed = { code: "cli_error", message: String(startErr) };
          }
          reject(makeCliError(parsed.code, parsed.message));
        }
      });
    },
  });

  Object.defineProperty(globalThis, "bern", {
    value: bernObj,
    writable: false,
    enumerable: true,
    configurable: false,
  });

  return function settle(callId, ok, payloadJson, errCode, errMsg) {
    const entry = pending.get(callId);
    if (!entry) return;
    pending.delete(callId);
    if (ok) {
      try {
        entry.resolve(JSON.parse(payloadJson));
      } catch (e) {
        entry.reject(makeCliError("invalid_result", String(e)));
      }
    } else {
      entry.reject(makeCliError(errCode, errMsg));
    }
  };
})
