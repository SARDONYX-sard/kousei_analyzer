import * as vscode from "vscode";

import { restartServer, sendSettings, stopServer } from "./server";
import { allowWord, disableRule } from "./settings";
import { state } from "./state";
import { createStatusBar } from "./statusBar";

export async function activate(context: vscode.ExtensionContext): Promise<void> {
  state.output = vscode.window.createOutputChannel("Kousei Analyzer", { log: true });
  createStatusBar(context);

  context.subscriptions.push(
    state.output,
    vscode.commands.registerCommand("kousei.restartServer", () => restartServer(context)),
    vscode.commands.registerCommand("kousei.stopServer", stopServer),
    vscode.commands.registerCommand("kousei.fixAll", fixAll),
    vscode.commands.registerCommand("kousei.allowWord", allowWord),
    vscode.commands.registerCommand("kousei.disableRule", disableRule),
    vscode.workspace.onDidChangeConfiguration(async (event) => {
      const isStartSetting = ["kousei.languages", "kousei.server"].some((name) => event.affectsConfiguration(name));
      // One that the user has stopped stays so.
      if (isStartSetting && state.client) await restartServer(context);
      else if (event.affectsConfiguration("kousei")) await sendSettings();
    }),
  );

  await restartServer(context);
}

export async function deactivate(): Promise<void> {
  await stopServer();
}

/** Corrects what is clear in the document of the active editor. */
async function fixAll(): Promise<void> {
  await vscode.commands.executeCommand("editor.action.sourceAction", {
    kind: "source.fixAll.kousei",
    apply: "first",
  });
}
