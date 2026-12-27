import * as vscode from "vscode";

const config = () => vscode.workspace.getConfiguration("kousei");

/** What the server is told: see `ClientOptions` in crates/kousei_analyzer/src/server.rs. */
export function serverSettings(): Record<string, unknown> {
  return {
    severity: config().get<string>("severity", "warn"),
    allow: config().get<string[]>("allow", []),
    rules: config().get<Record<string, unknown>>("rules", {}),
    hasCommands: true,
  };
}

export const languages = (): string[] => config().get<string[]>("languages", []);

export const serverPath = (): string => config().get<string>("server.path", "");

/** The settings of the workspace, or those of the user if none is open. */
function target(): vscode.ConfigurationTarget {
  const { Workspace, Global } = vscode.ConfigurationTarget;
  return vscode.workspace.workspaceFolders?.length ? Workspace : Global;
}

/** `kousei.allowWord`: nothing is reported in `word` any more. */
export async function allowWord(word: unknown): Promise<void> {
  if (typeof word !== "string") return;
  const words = config().get<string[]>("allow", []);
  if (!words.includes(word)) await config().update("allow", [...words, word], target());
}

/** `kousei.disableRule`: `rule` is an id, e.g. `max-ten`. */
export async function disableRule(rule: unknown): Promise<void> {
  if (typeof rule !== "string") return;
  // Only those of the target: VS Code merges the objects of the user and of the workspace.
  const values = config().inspect<Record<string, unknown>>("rules");
  const isWorkspace = target() === vscode.ConfigurationTarget.Workspace;
  const rules = isWorkspace ? values?.workspaceValue : values?.globalValue;
  await config().update("rules", { ...rules, [rule]: false }, target());
}
