/**
 * Tipos do objeto global que o Tauri injeta na página.
 *
 * Com `"withGlobalTauri": true` no tauri.conf.json, o Tauri põe a API em
 * `window.__TAURI__`, sem precisar de npm nem bundler. Este arquivo só ensina
 * ao TypeScript o formato das duas partes que usamos.
 *
 * Arquivo `.d.ts` = só declarações de tipo: não gera JavaScript.
 */

interface EventoTauri<T> {
  payload: T;
}

interface Window {
  /** A aparência salva, injetada pelo Rust antes de qualquer script (veja tema-inicial.ts). */
  __APARENCIA__?: Aparencia;
  /** Só nas janelas de widget: qual widget é ("progresso", "etapas", "historico"). Vem de widgets.rs. */
  __WIDGET__?: string;
  /** O idioma e o dicionário dele (ui/i18n/<idioma>.json), carregados por tema-inicial.ts. */
  __IDIOMA__?: string;
  __I18N__?: Record<string, string>;
  __TAURI__?: {
    core: {
      /** Chama um `#[tauri::command]` do Rust. A promise rejeita com a mensagem do erro. */
      invoke<T>(comando: string, argumentos?: Record<string, unknown>): Promise<T>;
    };
    event: {
      /** Escuta um evento emitido pelo Rust (`app.emit`). Devolve a função de parar. */
      listen<T>(nome: string, ao_receber: (evento: EventoTauri<T>) => void): Promise<() => void>;
    };
  };
}
