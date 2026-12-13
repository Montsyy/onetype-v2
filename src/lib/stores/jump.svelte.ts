export interface JumpRequest {
  path: string;
  line: number;
  column: number;
  length: number;
}

export interface AnchorRequest {
  path: string;
  heading: string;
}

class JumpState {
  request = $state<JumpRequest | null>(null);
  anchor = $state<AnchorRequest | null>(null);

  toAnchor(request: AnchorRequest): void {
    this.anchor = { ...request };
  }

  takeAnchor(path: string): string | null {
    const anchor = this.anchor;
    if (!anchor || anchor.path !== path) return null;
    this.anchor = null;
    return anchor.heading;
  }

  to(request: JumpRequest): void {
    this.request = { ...request };
  }

  take(path: string): JumpRequest | null {
    const request = this.request;
    if (!request || request.path !== path) return null;
    this.request = null;
    return request;
  }
}

export const jump = new JumpState();
