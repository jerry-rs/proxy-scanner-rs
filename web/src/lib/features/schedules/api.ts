import { request } from '#lib/http.js';
import type {
	CreateScheduleTaskInput,
	ScheduleTask,
	ScheduleRunner,
	TriggerScheduleTaskResponse,
	UpdateScheduleTaskInput,
	UpdateScheduleRunnerInput
} from './types.js';

export const schedulesApi = {
	list(): Promise<ScheduleTask[]> {
		return request<ScheduleTask[]>('/scheduled-tasks');
	},

	listRunners(): Promise<ScheduleRunner[]> {
		return request<ScheduleRunner[]>('/scheduled-tasks/runners');
	},

	updateRunner(id: number, input: UpdateScheduleRunnerInput): Promise<ScheduleRunner> {
		return request<ScheduleRunner>(`/scheduled-tasks/runners/${id}`, {
			method: 'PATCH',
			body: input
		});
	},

	removeRunner(id: number): Promise<void> {
		return request<void>(`/scheduled-tasks/runners/${id}`, {
			method: 'DELETE'
		});
	},

	create(input: CreateScheduleTaskInput): Promise<ScheduleTask> {
		return request<ScheduleTask>('/scheduled-tasks', {
			method: 'POST',
			body: input
		});
	},

	update(id: number, input: UpdateScheduleTaskInput): Promise<ScheduleTask> {
		return request<ScheduleTask>(`/scheduled-tasks/${id}`, {
			method: 'PATCH',
			body: input
		});
	},

	remove(id: number): Promise<void> {
		return request<void>(`/scheduled-tasks/${id}`, {
			method: 'DELETE'
		});
	},

	triggerRun(id: number): Promise<TriggerScheduleTaskResponse> {
		return request<TriggerScheduleTaskResponse>(`/scheduled-tasks/${id}/run`, {
			method: 'POST'
		});
	}
};
