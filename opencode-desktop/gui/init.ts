import plugin from "@opencode/plugin"
import type { Bridge } from "./shared"
import { installShell } from "./shell"
import { installChat } from "./chat"
import { installReview } from "./review"
import { installTools } from "./tools"

export default plugin.defineWindow(ctx => {
  const bridge: Bridge = installShell(ctx)
  installChat(ctx, bridge)
  installReview(ctx, bridge)
  installTools(ctx, bridge)
})
