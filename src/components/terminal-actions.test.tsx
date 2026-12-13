import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";

import { MarkdownBody } from "@/components/markdown-body";
import { appStore } from "@/stores/app-store";
import { terminalStore } from "@/stores/terminal-store";

vi.mock("@/lib/bridge", () => ({ desktop: {} }));

describe("Run in terminal (escondido da cara, 2026-12-13)", () => {
  it("não é oferecido: terminal é da base, para programadores", async () => {
    const run = vi.spyOn(terminalStore, "runSnippet").mockResolvedValue(undefined);
    vi.spyOn(appStore, "getSnapshot").mockReturnValue({
      ...appStore.getSnapshot(),
      activeProjectId: "project",
    });
    render(<MarkdownBody>{"```bash\nls -la\n```\n\n```json\n{}\n```"}</MarkdownBody>);

    expect(screen.queryByRole("button", { name: "Run in terminal" })).toBeNull();
    expect(screen.getAllByRole("button", { name: "Copy code" })).toHaveLength(2);
    expect(run).not.toHaveBeenCalled();
  });
});
