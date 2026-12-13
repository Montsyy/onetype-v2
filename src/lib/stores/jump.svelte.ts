export interface JumpRequest {
  path: string;
  line: number;
  column: number;
  length: number;
}

class JumpState {
  request = $state<JumpRequest | null>(null);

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
