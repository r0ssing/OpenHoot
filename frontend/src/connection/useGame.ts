import { useCallback, useEffect, useRef, useState } from 'react';
import type { ClientMessage } from '../generated/ClientMessage';
import type { ServerMessage } from '../generated/ServerMessage';
import type { Snapshot } from '../generated/Snapshot';

export type Role = 'host' | 'player';
const key = (pin: string, role: Role) => `openhoot:${role}:${pin}`;
export function saveToken(pin: string, role: Role, token: string) {
  sessionStorage.setItem(key(pin, role), token);
}
export function getToken(pin: string, role: Role) {
  return sessionStorage.getItem(key(pin, role));
}

export function useGame(pin: string, role: Role, nickname?: string) {
  const [state, setState] = useState<Snapshot>();
  const [receivedAt, setReceivedAt] = useState(0);
  const [status, setStatus] = useState('Connecting…');
  const [error, setError] = useState('');
  const [closed, setClosed] = useState(false);
  const [busy, setBusy] = useState(false);
  const socket = useRef<WebSocket | null>(null);

  useEffect(() => {
    let disposed = false;
    let terminal = false;
    let attempt = 0;
    let timer: ReturnType<typeof setTimeout>;
    let current: WebSocket;
    function connect() {
      if (disposed || terminal) return;
      setStatus(attempt ? 'Connection lost. Reconnecting…' : 'Connecting…');
      current = new WebSocket(
        `${location.protocol === 'https:' ? 'wss:' : 'ws:'}//${location.host}/api/ws`,
      );
      socket.current = current;
      current.onopen = () => {
        const token = getToken(pin, role);
        const message: ClientMessage =
          role === 'host'
            ? { type: 'authenticate', version: 1, pin, token: token ?? '' }
            : token
              ? { type: 'resume', version: 1, pin, token }
              : { type: 'join', version: 1, pin, nickname: nickname ?? '' };
        current.send(JSON.stringify(message));
      };
      current.onmessage = ({ data }) => {
        if (disposed) return;
        let message: ServerMessage;
        try {
          message = JSON.parse(data);
        } catch {
          current.close();
          return;
        }
        switch (message.type) {
          case 'welcome':
            saveToken(pin, role, message.token);
            attempt = 0;
            setStatus('Connected');
            setError('');
            setBusy(false);
            break;
          case 'snapshot':
            setState(message.state);
            setReceivedAt(performance.now());
            break;
          case 'ack':
            setBusy(false);
            break;
          case 'error':
            setError(message.message);
            setBusy(false);
            if (message.request_id === null) {
              terminal = true;
              setClosed(true);
              setStatus('Unable to connect');
              current.close();
            }
            break;
          case 'closed':
            terminal = true;
            setClosed(true);
            setStatus('Game ended');
            setError(message.reason);
            current.close();
            break;
        }
      };
      current.onclose = () => {
        if (disposed || terminal) return;
        setBusy(false);
        setStatus('Connection lost. Reconnecting…');
        const delay =
          Math.min(10_000, 500 * 2 ** Math.min(attempt++, 5)) +
          Math.random() * 300;
        timer = setTimeout(connect, delay);
      };
    }
    // Deferring avoids a phantom join during React's development StrictMode effect probe.
    timer = setTimeout(connect, 0);
    return () => {
      disposed = true;
      clearTimeout(timer);
      current?.close();
    };
  }, [pin, role, nickname]);

  const send = useCallback((message: ClientMessage) => {
    if (socket.current?.readyState !== WebSocket.OPEN) return;
    setError('');
    setBusy(true);
    socket.current.send(JSON.stringify(message));
  }, []);
  return { state, receivedAt, status, error, closed, busy, send };
}
