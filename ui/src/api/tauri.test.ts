import { invoke } from "@tauri-apps/api/core";
import { relaunch } from "@tauri-apps/plugin-process";
import { check, type DownloadEvent, type Update } from "@tauri-apps/plugin-updater";
import { beforeEach, describe, expect, it, vi } from "vitest";
import {
  allowAnalyses,
  checkForAppUpdate,
  isAnalysisRunning,
  openReleasesPage,
  stopAnalyses,
} from "./tauri";

vi.mock("@tauri-apps/api/core");
vi.mock("@tauri-apps/plugin-process");
vi.mock("@tauri-apps/plugin-updater");

function mockBackend(responses: Record<string, unknown>) {
  vi.mocked(invoke).mockImplementation(async (command) => {
    if (!(command in responses)) throw new Error(`comando inesperado: ${command}`);
    return responses[command];
  });
}

describe("checkForAppUpdate sem autoatualização", () => {
  beforeEach(() => {
    vi.resetAllMocks();
  });

  it("consulta a Release pelo backend e não oferece download nem instalação", async () => {
    const appInfo = { version: "0.2.0", can_self_update: false };
    mockBackend({
      get_app_info: appInfo,
      check_remote_release: { version: "0.3.0", notes: "Novidades" },
    });

    expect(await checkForAppUpdate()).toEqual({
      appInfo,
      update: { version: "0.3.0", notes: "Novidades" },
    });
    expect(check).not.toHaveBeenCalled();
  });

  it("devolve update nulo quando já está na última versão", async () => {
    mockBackend({
      get_app_info: { version: "0.2.0", can_self_update: false },
      check_remote_release: null,
    });

    expect((await checkForAppUpdate()).update).toBeNull();
  });
});

describe("checkForAppUpdate com autoatualização", () => {
  const download = vi.fn<Update["download"]>();
  const install = vi.fn<Update["install"]>();

  beforeEach(() => {
    vi.resetAllMocks();
    mockBackend({ get_app_info: { version: "0.2.0", can_self_update: true } });
    vi.mocked(check).mockResolvedValue({
      version: "0.3.0",
      body: "Novidades",
      download,
      install,
    } as unknown as Update);
  });

  function downloadEmits(...events: DownloadEvent[]) {
    download.mockImplementation(async (onEvent) => {
      events.forEach((event) => onEvent?.(event));
    });
  }

  async function availableUpdate() {
    const { update } = await checkForAppUpdate();
    return update!;
  }

  it("usa o plugin e devolve a versão com as notas", async () => {
    expect(await availableUpdate()).toMatchObject({ version: "0.3.0", notes: "Novidades" });
  });

  it("devolve update nulo quando o plugin não encontra versão nova", async () => {
    vi.mocked(check).mockResolvedValue(null);

    expect((await checkForAppUpdate()).update).toBeNull();
  });

  it("informa o progresso em porcentagem quando o tamanho é conhecido", async () => {
    downloadEmits(
      { event: "Started", data: { contentLength: 200 } },
      { event: "Progress", data: { chunkLength: 50 } },
      { event: "Progress", data: { chunkLength: 150 } },
      { event: "Finished" },
    );
    const onProgress = vi.fn();

    await (await availableUpdate()).download!(onProgress);

    expect(onProgress.mock.calls).toEqual([[0], [25], [100]]);
  });

  it("informa progresso nulo quando o tamanho não vem", async () => {
    downloadEmits(
      { event: "Started", data: {} },
      { event: "Progress", data: { chunkLength: 50 } },
      { event: "Finished" },
    );
    const onProgress = vi.fn();

    await (await availableUpdate()).download!(onProgress);

    expect(onProgress.mock.calls).toEqual([[null]]);
  });

  it("reabre o app só depois que a instalação termina", async () => {
    let finishInstall = () => {};
    install.mockReturnValue(new Promise((resolve) => (finishInstall = resolve)));

    const installing = (await availableUpdate()).install!();
    await Promise.resolve();
    // No Windows o processo encerra aqui: install() nunca retorna.
    expect(install).toHaveBeenCalledOnce();
    expect(relaunch).not.toHaveBeenCalled();

    finishInstall();
    await installing;
    expect(relaunch).toHaveBeenCalledOnce();
  });

  it("conclui a instalação mesmo se o app não consegue reabrir sozinho", async () => {
    install.mockResolvedValue();
    vi.mocked(relaunch).mockRejectedValue(new Error("processo não encontrado"));

    await expect((await availableUpdate()).install!()).resolves.toBeUndefined();
  });

  it("não reabre o app se a instalação falha", async () => {
    install.mockRejectedValue(new Error("sem permissão"));

    await expect((await availableUpdate()).install!()).rejects.toThrow("sem permissão");
    expect(relaunch).not.toHaveBeenCalled();
  });
});

describe("comandos usados pela atualização", () => {
  it.each([
    ["open_releases_page", openReleasesPage, undefined],
    ["is_analysis_running", isAnalysisRunning, true],
    ["stop_analyses", stopAnalyses, undefined],
    ["allow_analyses", allowAnalyses, undefined],
  ])("%s", async (command, call, response) => {
    vi.resetAllMocks();
    mockBackend({ [command]: response });

    expect(await call()).toBe(response);
    expect(invoke).toHaveBeenCalledWith(command);
  });
});
