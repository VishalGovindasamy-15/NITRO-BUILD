import path from 'node:path';
import { defineConfig } from '@playwright/test';
const reports=process.env.NITRO_REPORT_DIR||path.resolve('../reports/M05A/browser-'+Date.now());
export default defineConfig({testDir:'./tests',workers:1,timeout:60000,use:{baseURL:process.env.NITRO_TEST_URL||'http://127.0.0.1:3210',headless:true,hasTouch:true,launchOptions:{executablePath:'/usr/bin/google-chrome',args:[...(process.env.NITRO_WAV?['--use-fake-device-for-media-stream','--use-file-for-fake-audio-capture='+process.env.NITRO_WAV+'%noloop']:[]),'--no-sandbox','--use-angle=swiftshader','--enable-unsafe-swiftshader']},trace:'retain-on-failure'},reporter:[['list'],['json',{outputFile:path.join(reports,'browser-results.json')}]],outputDir:path.join(reports,'artifacts')});
