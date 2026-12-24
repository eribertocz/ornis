// The stage of a test file: one provider, prepared and without its administration key, and one browser.

import { after, before } from "node:test";
import { Device, launch } from "./browser.mjs";
import { Installation } from "./preparation.mjs";
import { Provider } from "./provider.mjs";
import { enroll } from "./signin.mjs";

/**
 * Set the stage before the tests of a file and clean it after them, also when they fail.
 * `prepare` runs while the administration key of the preparation is still there.
 */
export function stage({ prepare = async () => undefined, settings = {} } = {}) {
  const scene = { count: 0 };
  before(async () => {
    scene.provider = await Provider.make(settings);
    await scene.provider.start({ preparation: true });
    scene.installation = await Installation.prepare(scene.provider);
    await prepare(scene.installation);
    await scene.installation.finish();
    scene.browser = await launch(scene.provider.authority);
  });
  after(async () => {
    await scene.browser?.close();
    await (scene.installation ?? scene.provider)?.remove();
  });
  /** A device without a person. */
  scene.device = (options) => Device.make(scene.browser, scene.provider, options);
  /** An invented person in `group` with one passkey and an open session of the provider. */
  scene.person = async (group = "ornis-reader") => {
    scene.count += 1;
    const id = await scene.installation.createPerson(`person-${scene.count}`, group);
    const device = await scene.device();
    await enroll(device, await scene.installation.loginCode(id));
    return { id, device };
  };
  return scene;
}
