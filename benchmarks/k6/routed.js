import http from 'k6/http';
import { check } from 'k6';

export const options = {
  noConnectionReuse: true,
  scenarios: {
    default: {
      executor: 'constant-vus',
      vus: 20,
      duration: '30s',
      gracefulStop: '2s',
    },
  },
  thresholds: {
    http_req_failed: ['rate<0.05'],
    http_req_duration: ['p(95)<500'],
  },
};

const params = {
  headers: {
    'x-api-key': __ENV.MESHLITE_API_KEY || 'meshlite-demo-key',
    'x-meshlite-benchmark': 'true',
  },
  timeout: '2s',
};

export default function () {
  const res = http.get('http://127.0.0.1:8000/api/protected', params);
  check(res, { 'routed status 200': (r) => r.status === 200 });
}
