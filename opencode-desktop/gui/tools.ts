import type { Feature } from "./shared"
import { installDraftCommand } from "./tools-draft"
import { installMentions } from "./tools-mentions"
import { installTaskDraft } from "./tools-task"

export const installTools: Feature = (ctx, bridge) => {
  installMentions(ctx, bridge)
  installTaskDraft(ctx, bridge)
  installDraftCommand(ctx, bridge)
}
