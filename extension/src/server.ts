import * as path from "node:path";
import * as vscode from "vscode";
import { LanguageClient, type LanguageClientOptions, type ServerOptions } from "vscode-languageclient/node";

import { languages, serverPath, serverSettings } from "./settings";
import { state } from "./state";

/** `kousei.server.path`, else the server in the VSIX. */
function serverCommand(context: vscode.ExtensionContext): string {
  const exe = process.platform === "win32" ? "kousei_analyzer.exe" : "kousei_analyzer";
  return serverPath() || context.asAbsolutePath(path.join("build", exe));
}

let watcher: vscode.FileSystemWatcher | undefined;

/** One for all clients: a client does not dispose of it. */
function configWatcher(context: vscode.ExtensionContext): vscode.FileSystemWatcher {
  if (!watcher) {
    watcher = vscode.workspace.createFileSystemWatcher("**/kousei.toml");
    context.subscriptions.push(watcher);
  }
  return watcher;
}

/** Starts the server with the settings as they are now. */
export async function startServer(context: vscode.ExtensionContext): Promise<void> {
  const command = serverCommand(context);
  const serverOptions: ServerOptions = {
    run: { command },
    debug: { command, options: { env: { ...process.env, RUST_LOG: "debug" } } },
  };
  const clientOptions: LanguageClientOptions = {
    documentSelector: languages().flatMap((language) => [
      { scheme: "file", language },
      { scheme: "untitled", language },
    ]),
    initializationOptions: serverSettings,
    outputChannel: state.output,
    synchronize: { fileEvents: configWatcher(context) },
  };

  const client = new LanguageClient("kousei", "Kousei Analyzer", serverOptions, clientOptions);
  state.client = client;
  try {
    await client.start();
  } catch (error) {
    state.output?.error(`${command}: ${String(error)}`);
    void vscode.window.showErrorMessage(`校正サーバーを起動できません: ${command}`);
  }
}

export async function stopServer(): Promise<void> {
  const client = state.client;
  state.client = undefined;
  // One that could not start cannot be stopped either.
  if (client?.isRunning()) await client.stop();
}

/** Tells the running server that `kousei.allow` or `kousei.rules` have changed. */
export async function sendSettings(): Promise<void> {
  if (state.client?.isRunning()) {
    await state.client.sendNotification("workspace/didChangeConfiguration", { settings: serverSettings() });
  }
}
