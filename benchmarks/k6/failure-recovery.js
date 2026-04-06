import http from 'k6/http';
import { sleep } from 'k6';

export const options = {
  noConnectionReuse: true,
  scenarios: {
    default: {
      executor: 'ramping-vus',
      gracefulStop: '2s',
      stages: [
        { duration: '10s', target: 10 },
        { duration: '15s', target: 20 },
        { duration: '10s', target: 0 },
      ],
    },
  },
};

const params = {
  headers: {
    'x-api-key': __ENV.MESHLITE_API_KEY || 'meshlite-demo-key',
    'content-type': 'application/json',
    'x-meshlite-benchmark': 'true',
  },
  timeout: '2s',
};

export function setup() {
  http.post('http://127.0.0.1:8001/admin/weights', JSON.stringify({ weight_v1: 90, weight_v2: 10 }), params);
}

export default function () {
  if (__ITER === 10) {
    http.post('http://127.0.0.1:8001/admin/failure-mode', JSON.stringify({ mode: 'always_fail' }), params);
  }
  if (__ITER === 70) {
    http.post('http://127.0.0.1:8001/admin/failure-mode', JSON.stringify({ mode: 'off' }), params);
    http.post('http://127.0.0.1:8001/admin/circuit-breaker/reset', '', params);
  }
  http.get('http://127.0.0.1:8000/api/protected', params);
  sleep(0.2);
}
