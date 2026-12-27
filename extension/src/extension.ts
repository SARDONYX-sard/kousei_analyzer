import * as vscode from "vscode";

import { sendSettings, startServer, stopServer } from "./server";
import { allowWord, disableRule } from "./settings";
import { state } from "./state";

export async function activate(context: vscode.ExtensionContext): Promise<void> {
  state.output = vscode.window.createOutputChannel("Kousei Analyzer", { log: true });

  const restart = async (): Promise<void> => {
    await stopServer();
    await startServer(context);
  };

  context.subscriptions.push(
    state.output,
    vscode.commands.registerCommand("kousei.restartServer", restart),
    vscode.commands.registerCommand("kousei.fixAll", fixAll),
    vscode.commands.registerCommand("kousei.allowWord", allowWord),
    vscode.commands.registerCommand("kousei.disableRule", disableRule),
    vscode.workspace.onDidChangeConfiguration(async (event) => {
      const isStartSetting = ["kousei.languages", "kousei.server"].some((name) => event.affectsConfiguration(name));
      if (isStartSetting) await restart();
      else if (event.affectsConfiguration("kousei")) await sendSettings();
    }),
  );

  await startServer(context);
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
