import * as vscode from "vscode";

let item: vscode.StatusBarItem | undefined;

/** The item is only there while no server runs. A click starts one. */
export function createStatusBar(context: vscode.ExtensionContext): void {
  item = vscode.window.createStatusBarItem("kousei.server", vscode.StatusBarAlignment.Left);
  item.name = "Kousei Analyzer";
  item.command = "kousei.restartServer";
  context.subscriptions.push(item);
}

export function showStopped(why: "byUser" | "crashed"): void {
  if (!item) return;
  const isCrash = why === "crashed";
  item.text = isCrash ? "$(error) 校正" : "$(debug-stop) 校正";
  item.backgroundColor = isCrash ? new vscode.ThemeColor("statusBarItem.errorBackground") : undefined;
  item.tooltip = `校正サーバーは${isCrash ? "異常終了しました" : "停止中です"}。クリックで再び始めます。`;
  item.show();
}

export const hideStopped = (): void => item?.hide();
