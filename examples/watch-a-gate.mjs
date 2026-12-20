// For a reviewer or a bot: rehearse a proposal that waits in a Gate and say whether it deserves a look.
import { proposal } from "../npm/index.js";

const r = await proposal({ gate: "CAUXYBTKCM53VHDK5JGCKOXW3Z7KLNA5FOPY3AWRFK2BALJCSLEVTMYH", number: 2 });
console.log(r.dry ? `It would not run today: ${r.dry}` : r.plan.summary.verdict);
process.exitCode = r.dry ? 1 : r.exit;
