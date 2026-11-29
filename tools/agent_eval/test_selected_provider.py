"""Catch model substitutions, missing tool results and undeclared extra requests."""
import copy
import http.client
import json
from pathlib import Path
import sys
import tempfile
import unittest
import urllib.error
import urllib.request
from urllib.parse import urlsplit

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from agent_eval.selected_plan import ROOT, DIRECTORY
from agent_eval.selected_provider import chat, http_provider, validate, warmup

PROFILES = json.loads((ROOT / DIRECTORY / 'profiles.json').read_text())
EXPECTED = ['normalize_total', 'return value + 2']


class SelectedProviderTests(unittest.TestCase):
    def test_scripted_shell_preserves_the_old_default_and_bounds_product_waiting(self):
        from agent_eval.algorithm_admission import CLIENT_WALL_SECONDS
        for settings, expected in [({}, 10000), ({'timeout_ms': CLIENT_WALL_SECONDS * 1000}, 45000)]:
            with self.subTest(settings=settings):
                first = json.loads(chat('fixed-model', 'fixed-command', True, **settings).split(b'\n\n')[0][6:])
                call, = first['choices'][0]['delta']['tool_calls']
                self.assertEqual(call['function']['name'], 'shell')
                self.assertEqual(json.loads(call['function']['arguments']), {
                    'command': 'fixed-command', 'workdir': '/workspace', 'timeout': expected, 'background': False})
        for value in (True, 10000.0, 0, 45001, 60000):
            with self.subTest(timeout=value), self.assertRaisesRegex(ValueError, 'declared scripted shell budget'):
                chat('fixed-model', 'fixed-command', True, timeout_ms=value)

    def codex(self):
        return {'type': 'response.create', 'model': 'gpt-6-luna', 'reasoning': {'effort': 'high'}, 'service_tier': 'priority',
                'input': [{'type': 'additional_tools', 'tools': [{'type': 'namespace', 'name': 'functions',
                    'tools': [{'type': 'custom', 'name': 'exec'}]}]}]}

    def test_http_responses_preserve_settings_tool_results_and_request_limit(self):
        profile = PROFILES['codex-luna-fast']
        initial = self.codex()
        del initial['type']
        initial['stream'] = True
        with tempfile.TemporaryDirectory() as temporary:
            with http_provider(profile, 'printf control', EXPECTED, Path(temporary)) as (endpoint, requests, errors, warmups):
                parsed = urlsplit(endpoint)
                connection = http.client.HTTPConnection(parsed.hostname, parsed.port, timeout=3)
                connection.request('GET', '/v1/responses', headers={'Upgrade': 'websocket',
                    'Connection': 'Upgrade', 'Sec-WebSocket-Version': '13',
                    'Sec-WebSocket-Key': 'dGhlIHNhbXBsZSBub25jZQ=='})
                response = connection.getresponse()
                self.assertEqual((response.version, response.status, response.read()), (11, 426, b''))
                connection.close()
                self.assertEqual(requests, [])
                def post(value):
                    request = urllib.request.Request(endpoint + '/v1/responses', json.dumps(value).encode(),
                                                     {'Content-Type': 'application/json'})
                    with urllib.request.urlopen(request, timeout=3) as response:
                        self.assertEqual(response.headers['Content-Type'], 'text/event-stream')
                        return response.read().decode()
                first = post(initial)
                self.assertIn('event: response.completed', first)
                self.assertIn('custom_tool_call', first)
                followup = {**initial, 'input': [{'type': 'custom_tool_call_output', 'call_id': 'call_m1',
                                                 'output': '\n'.join(EXPECTED)}]}
                self.assertIn('M1 scripted tool exchange completed.', post(followup))
                self.assertEqual(len(requests), 2)
                self.assertEqual((errors, warmups), ([], []))
                with self.assertRaises(urllib.error.HTTPError) as refused:
                    post(followup)
                self.assertEqual(refused.exception.code, 400)
                refused.exception.close()
                self.assertEqual(len(errors), 1)
            saved = json.loads((Path(temporary) / 'provider.json').read_text())
            self.assertEqual(saved['negotiations'], [{'path': '/v1/responses', 'method': 'GET', 'status': 426}])

    def test_http_negotiation_cannot_accept_prompt_bodies_or_other_routes(self):
        for path, headers in [('/v1/other', {'Upgrade': 'websocket', 'Connection': 'Upgrade',
                                           'Sec-WebSocket-Version': '13'}),
                              ('/v1/responses', {'Upgrade': 'websocket', 'Connection': 'Upgrade',
                                                'Sec-WebSocket-Version': '13', 'Content-Length': '1'}),
                              ('/v1/responses', {})]:
            with self.subTest(path=path, headers=headers), tempfile.TemporaryDirectory() as temporary:
                with http_provider(PROFILES['codex-luna-fast'], 'printf control', EXPECTED, Path(temporary)) as (endpoint, requests, errors, _):
                    parsed = urlsplit(endpoint)
                    connection = http.client.HTTPConnection(parsed.hostname, parsed.port, timeout=3)
                    connection.request('GET', path, headers=headers)
                    response = connection.getresponse()
                    self.assertEqual(response.status, 400)
                    response.read()
                    connection.close()
                    self.assertEqual(requests, [])
                    self.assertEqual(len(errors), 1)

    def test_negotiation_is_bounded_and_only_available_to_codex(self):
        for name, statuses in [('codex-luna-fast', [426, 426, 400]), ('opencode2-glm-flash', [400])]:
            with self.subTest(profile=name), tempfile.TemporaryDirectory() as temporary:
                with http_provider(PROFILES[name], 'printf control', EXPECTED, Path(temporary)) as (endpoint, requests, errors, _):
                    parsed = urlsplit(endpoint)
                    for status in statuses:
                        connection = http.client.HTTPConnection(parsed.hostname, parsed.port, timeout=3)
                        connection.request('GET', '/v1/responses', headers={'Upgrade': 'websocket',
                            'Connection': 'Upgrade', 'Sec-WebSocket-Version': '13'})
                        response = connection.getresponse()
                        self.assertEqual(response.status, status)
                        response.read()
                        connection.close()
                    self.assertEqual(requests, [])
                    self.assertEqual(len(errors), 1)

    def test_http_cannot_change_codex_profile_or_omit_streaming(self):
        request = self.codex()
        del request['type']
        request['stream'] = True
        for key, value in [('model', 'other'), ('reasoning', {'effort': 'low'}),
                           ('service_tier', 'default'), ('stream', False), ('type', 'response.create')]:
            with self.subTest(key=key), self.assertRaises(ValueError):
                validate(PROFILES['codex-luna-fast'], '/v1/responses', {**request, key: value},
                         0, EXPECTED, request, transport='http')

    def test_native_profiles_keep_their_identity_effort_and_speed(self):
        for name, profile in PROFILES.items():
            with self.subTest(profile=name):
                if profile['client'] == 'codex':
                    path, request = '/v1/responses', self.codex()
                    initial = copy.deepcopy(request)
                    validate(profile, path, request, 0, EXPECTED, initial)
                    request['input'] = [{'type': 'custom_tool_call_output', 'call_id': 'call_m1', 'output': '\n'.join(EXPECTED)}]
                else:
                    path = '/v1/chat/completions'
                    request = {'model': profile['model']['id'], 'reasoning_effort': 'high', 'stream': True,
                               'tools': [{'type': 'function', 'function': {'name': 'shell'}}], 'messages': []}
                    initial = copy.deepcopy(request)
                    validate(profile, path, request, 0, EXPECTED, initial)
                    request['messages'] = [{'role': 'tool', 'tool_call_id': 'call_m1', 'content': '\n'.join(EXPECTED)}]
                validate(profile, path, request, 1, EXPECTED, initial)

    def test_codex_model_reasoning_and_fast_are_checked_on_the_wire(self):
        original = self.codex()
        for key, value in [('model', 'gpt-6-astra'), ('reasoning', {'effort': 'low'}), ('service_tier', 'default')]:
            request = copy.deepcopy(original)
            request[key] = value
            with self.subTest(key=key), self.assertRaises(ValueError):
                validate(PROFILES['codex-luna-fast'], '/v1/responses', request, 0, EXPECTED, self.codex())

    def test_missing_failed_or_duplicate_tool_results_do_not_complete_the_exchange(self):
        request = self.codex()
        for outputs in ([], [{'type': 'custom_tool_call_output', 'call_id': 'call_m1', 'output': 'normalize_total: command failed'}],
                        [{'type': 'custom_tool_call_output', 'call_id': 'call_m1', 'output': '\n'.join(EXPECTED)}] * 2):
            request['input'] = outputs
            with self.subTest(outputs=outputs), self.assertRaises(ValueError):
                validate(PROFILES['codex-luna-fast'], '/v1/responses', request, 1, EXPECTED, self.codex())

    def test_extra_requests_and_other_routes_refuse_without_substitution(self):
        for path, index in [('/v1/responses', 2), ('/v1/chat/completions', 0)]:
            with self.subTest(path=path, index=index), self.assertRaises(ValueError):
                validate(PROFILES['codex-luna-fast'], path, self.codex(), index, EXPECTED, self.codex())

    def test_delegation_and_tool_result_misrouting_refuse(self):
        request = self.codex()
        request['input'][0]['tools'][0]['tools'].append({'type': 'function', 'name': 'spawn_agent'})
        with self.assertRaisesRegex(ValueError, 'delegation'):
            validate(PROFILES['codex-luna-fast'], '/v1/responses', request, 0, EXPECTED, request)
        request = self.codex()
        request['input'] = [{'type': 'custom_tool_call_output', 'call_id': 'someone_else', 'output': '\n'.join(EXPECTED)}]
        with self.assertRaisesRegex(ValueError, 'different call'):
            validate(PROFILES['codex-luna-fast'], '/v1/responses', request, 1, EXPECTED, self.codex())

    def test_warmup_cannot_hide_a_prompt_or_change_the_profile(self):
        request = self.codex()
        request.update(generate=False, input=[])
        events = warmup(PROFILES['codex-luna-fast'], '/v1/responses', request)
        self.assertEqual(events[-1]['response']['output'], [])
        request['input'] = [{'type': 'message', 'content': 'This would be model work'}]
        with self.assertRaisesRegex(ValueError, 'must not generate'):
            warmup(PROFILES['codex-luna-fast'], '/v1/responses', request)
        request.update(input=[], model='gpt-6-astra')
        with self.assertRaisesRegex(ValueError, 'changed model'):
            warmup(PROFILES['codex-luna-fast'], '/v1/responses', request)


if __name__ == '__main__':
    unittest.main()
