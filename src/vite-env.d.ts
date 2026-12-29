/// <reference types="vite/client" />

declare module "@novnc/novnc" {
  export default class RFB {
    constructor(target: HTMLElement, url: string, options?: Record<string, unknown>);
    scaleViewport: boolean;
    clipViewport: boolean;
    resizeSession: boolean;
    background: string;
    focus(options?: FocusOptions): void;
    disconnect(): void;
    addEventListener(type: string, listener: (event: Event) => void): void;
  }
}
