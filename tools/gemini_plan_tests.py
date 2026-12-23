import unittest
from tools.gemini_plan import models, command, approved_url

class GeminiTests(unittest.TestCase):
    def test_filter(self):
        session={'models':{'availableModels':[{'modelId':'gemini-flash','name':'Gemini Flash'},{'modelId':'claude','name':'Claude'}]}}
        self.assertEqual(models(session),['gemini-flash'])
        self.assertEqual(models({'configOptions':[{'category':'model','options':[{'name':'Gemini','value':'gemini-4'}]}]}),['gemini-4'])
    def test_link(self):
        self.assertFalse(approved_url('https://accounts.google.com.example.org'))
        self.assertFalse(approved_url('http://accounts.google.com'))
        self.assertTrue(approved_url('http://127.0.0.1:41633/onboarding'))
        self.assertFalse(approved_url('http://127.0.0.1:41633/other'))
        self.assertTrue(approved_url('https://accounts.google.com/o/oauth2/v2/auth?state=example'))
    def test_second_step(self):
        from unittest.mock import patch
        from tools.gemini_plan import continue_login
        with patch('tools.gemini_plan.subprocess.Popen') as launch:
            continue_login('https://not-google.example/login')
            continue_login('http://127.0.0.1:4222/onboarding')
            launch.assert_not_called()
            continue_login('https://accounts.google.com/o/oauth2/v2/auth?state=fixture')
            self.assertEqual(launch.call_count,1)
    def test_isolated(self):
        args=command()
        self.assertIn('--die-with-parent',args)
        self.assertIn('--sandbox',args)
        self.assertNotIn('--dangerously-skip-permissions',args)
        self.assertNotIn('/home/vishal/.config/OpenBot',' '.join(args))

class ProfileTests(unittest.TestCase):
    def test_isolated_profiles(self):
        from tools.gemini_plan import account_path
        from pathlib import Path
        root=Path('/tmp/example')
        self.assertEqual(account_path('default',root),root/'gemini-plan')
        self.assertNotEqual(account_path('a'*32,root),account_path('b'*32,root))
        with self.assertRaises(ValueError):account_path('../account',root)
    def test_logout_only_removes_selected_login(self):
        from tools.gemini_plan import account_path,logout
        from pathlib import Path
        from tempfile import TemporaryDirectory
        with TemporaryDirectory() as d:
            first,second=[account_path(x*32,Path(d)) for x in 'ab']
            rel='google/antigravity-acp/antigravity-oauth-token'
            for p in [first,second]:
                (p/rel).parent.mkdir(parents=True)
                (p/rel).write_text('fixture')
            (first/'history').write_text('retain')
            logout(first)
            self.assertFalse((first/rel).exists())
            self.assertTrue((second/rel).exists())
            self.assertTrue((first/'history').exists())
