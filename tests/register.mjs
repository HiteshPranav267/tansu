// Lets Node run the app's TypeScript directly (`npm test`): imports inside
// src/ leave out the `.ts`, so try adding it.
import { registerHooks } from "node:module";

registerHooks({
  resolve(specifier, context, next) {
    try {
      return next(specifier, context);
    } catch (e) {
      if (specifier.startsWith(".")) return next(`${specifier}.ts`, context);
      throw e;
    }
  },
});
