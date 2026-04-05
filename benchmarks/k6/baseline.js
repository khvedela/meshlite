import http from 'k6/http';
import { check } from 'k6';

export const options = {
  vus: 10,
  duration: '20s',
  thresholds: {
    http_req_failed: ['rate<0.01'],
    http_req_duration: ['p(95)<200'],
  },
};

export default function () {
  const res = http.get('http://127.0.0.1:7003/api/direct');
  check(res, { 'baseline status 200': (r) => r.status === 200 });
}

