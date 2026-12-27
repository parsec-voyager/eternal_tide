// What each frame of the game gives a graphics chip to draw, counted from under it: a Vulkan layer, between Godot and
// the driver. The triangles left once those outside the view and those turned away are dropped are the ones a chip
// like the headset's sorts into its bins, and a frame's time goes by them. Godot counts what it sends, and
// neither it nor the game's own numbers would tell that the backs of things are drawn again.
//
// For Mesa's lavapipe alone, which draws by the processor: it's the same count on every machine, and there it's the
// driver's own count of what's left of the triangles ("clipping primitives"). lavapipe takes that count before it drops
// the faces turned away, unless they're drawn as wires: so everything is, each triangle its three sides, and the count
// is three times the triangles. The picture is of no use then, but nothing that's counted goes by it. (Held to a ball
// of 19,800 triangles: 7,152 of them face the eye, 7,152 were counted.)
//
// A line for each picture shown in the file DRAW_COUNT names: the triangles left. (What was drawn since the last one
// without being shown is in it too: of a few pictures in a row, the last is the one to read.)
// tools/draw_limits.py builds it and says so to Vulkan.
#include <pthread.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <vulkan/vk_layer.h>
#include <vulkan/vulkan.h>

#define OUT __attribute__((visibility("default")))
#define CALL VKAPI_ATTR VkResult VKAPI_CALL

static PFN_vkGetInstanceProcAddr next_instance;
static PFN_vkGetDeviceProcAddr next_device;
// The driver's own of what's stood in for here, and what this asks it itself
static PFN_vkAllocateCommandBuffers allocate;
static PFN_vkBeginCommandBuffer begin;
static PFN_vkEndCommandBuffer end;
static PFN_vkQueuePresentKHR present;
static PFN_vkCreateGraphicsPipelines pipelines;
static PFN_vkQueueWaitIdle wait_idle;
static PFN_vkCmdResetQueryPool reset;
static PFN_vkCmdBeginQuery begin_count;
static PFN_vkCmdEndQuery end_count;
static PFN_vkGetQueryPoolResults results;

static VkDevice device;
static VkQueryPool pool;
static FILE *out;
static pthread_mutex_t lock = PTHREAD_MUTEX_INITIALIZER;
static uint64_t sides;

// The command buffers Godot has had made, each with a count of its own in the pool: begun with it, ended with it
enum { MOST = 4096 };
static struct {
    VkCommandBuffer buffer;
    enum { UNUSED, COUNTING, COUNTED } state;
} buffers[MOST];
static uint32_t many;

static uint32_t place_of(VkCommandBuffer buffer) {
    uint32_t i = 0;
    while (i < many && buffers[i].buffer != buffer) i++;
    return i;
}

// A buffer's count, if it has been drawn, added to the picture's
static void take(uint32_t i) {
    uint64_t found;
    if (buffers[i].state == COUNTED
        && results(device, pool, i, 1, sizeof found, &found, sizeof found, VK_QUERY_RESULT_64_BIT) == VK_SUCCESS)
        sides += found;
    if (buffers[i].state == COUNTED) buffers[i].state = UNUSED;
}

static CALL allocate_counted(VkDevice of, const VkCommandBufferAllocateInfo *info, VkCommandBuffer *made) {
    VkResult result = allocate(of, info, made);
    if (result != VK_SUCCESS || info->level != VK_COMMAND_BUFFER_LEVEL_PRIMARY) return result;
    pthread_mutex_lock(&lock);
    for (uint32_t k = 0; k < info->commandBufferCount; k++) {
        if (place_of(made[k]) < many) continue;
        if (many == MOST) {
            fprintf(stderr, "ERROR: draw_count.c: more than %d command buffers\n", MOST);
            break;
        }
        buffers[many++].buffer = made[k];
    }
    pthread_mutex_unlock(&lock);
    return result;
}

static CALL begin_counted(VkCommandBuffer buffer, const VkCommandBufferBeginInfo *info) {
    VkResult result = begin(buffer, info);
    pthread_mutex_lock(&lock);
    uint32_t i = place_of(buffer);
    if (result == VK_SUCCESS && i < many) {
        take(i);
        reset(buffer, pool, i, 1);
        begin_count(buffer, pool, i, 0);
        buffers[i].state = COUNTING;
    }
    pthread_mutex_unlock(&lock);
    return result;
}

static CALL end_counted(VkCommandBuffer buffer) {
    pthread_mutex_lock(&lock);
    uint32_t i = place_of(buffer);
    if (i < many && buffers[i].state == COUNTING) {
        end_count(buffer, pool, i);
        buffers[i].state = COUNTED;
    }
    pthread_mutex_unlock(&lock);
    return end(buffer);
}

static CALL present_counted(VkQueue queue, const VkPresentInfoKHR *info) {
    wait_idle(queue);
    pthread_mutex_lock(&lock);
    for (uint32_t i = 0; i < many; i++) take(i);
    fprintf(out, "%llu\n", (unsigned long long)(sides / 3));
    fflush(out);
    sides = 0;
    pthread_mutex_unlock(&lock);
    return present(queue, info);
}

static CALL pipelines_in_wires(VkDevice of, VkPipelineCache cache, uint32_t count, const VkGraphicsPipelineCreateInfo *infos,
                               const VkAllocationCallbacks *allocator, VkPipeline *made) {
    VkGraphicsPipelineCreateInfo *own = malloc(count * sizeof *own);
    VkPipelineRasterizationStateCreateInfo *wires = malloc(count * sizeof *wires);
    memcpy(own, infos, count * sizeof *own);
    for (uint32_t i = 0; i < count; i++) {
        if (!own[i].pRasterizationState) continue;
        wires[i] = *own[i].pRasterizationState;
        wires[i].polygonMode = VK_POLYGON_MODE_LINE;
        own[i].pRasterizationState = &wires[i];
    }
    VkResult result = pipelines(of, cache, count, own, allocator, made);
    free(own);
    free(wires);
    return result;
}

static CALL create_device(VkPhysicalDevice of, const VkDeviceCreateInfo *info, const VkAllocationCallbacks *allocator, VkDevice *made) {
    VkLayerDeviceCreateInfo *link = (VkLayerDeviceCreateInfo *)info->pNext;
    while (link && !(link->sType == VK_STRUCTURE_TYPE_LOADER_DEVICE_CREATE_INFO && link->function == VK_LAYER_LINK_INFO))
        link = (VkLayerDeviceCreateInfo *)link->pNext;
    if (!link) return VK_ERROR_INITIALIZATION_FAILED;
    PFN_vkGetInstanceProcAddr instance = link->u.pLayerInfo->pfnNextGetInstanceProcAddr;
    next_device = link->u.pLayerInfo->pfnNextGetDeviceProcAddr;
    link->u.pLayerInfo = link->u.pLayerInfo->pNext;

    // Counting and wires, asked for with what Godot asks for (in one of two places)
    VkDeviceCreateInfo own = *info;
    VkPhysicalDeviceFeatures features = {0}, *asked = &features;
    if (own.pEnabledFeatures) features = *own.pEnabledFeatures;
    for (VkBaseOutStructure *at = (VkBaseOutStructure *)own.pNext; at; at = at->pNext)
        if (at->sType == VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_FEATURES_2) asked = &((VkPhysicalDeviceFeatures2 *)at)->features;
    asked->pipelineStatisticsQuery = asked->fillModeNonSolid = VK_TRUE;
    if (asked == &features) own.pEnabledFeatures = &features;
    VkResult result = ((PFN_vkCreateDevice)instance(NULL, "vkCreateDevice"))(of, &own, allocator, made);
    if (result != VK_SUCCESS) return result;

    device = *made;
#define DRIVERS(call, name) call = (void *)next_device(device, name)
    DRIVERS(allocate, "vkAllocateCommandBuffers");
    DRIVERS(begin, "vkBeginCommandBuffer");
    DRIVERS(end, "vkEndCommandBuffer");
    DRIVERS(present, "vkQueuePresentKHR");
    DRIVERS(pipelines, "vkCreateGraphicsPipelines");
    DRIVERS(wait_idle, "vkQueueWaitIdle");
    DRIVERS(reset, "vkCmdResetQueryPool");
    DRIVERS(begin_count, "vkCmdBeginQuery");
    DRIVERS(end_count, "vkCmdEndQuery");
    DRIVERS(results, "vkGetQueryPoolResults");
    PFN_vkCreateQueryPool create_pool;
    DRIVERS(create_pool, "vkCreateQueryPool");
    const char *path = getenv("DRAW_COUNT");
    out = path ? fopen(path, "w") : NULL;
    if (!out) {
        fprintf(stderr, "ERROR: draw_count.c: no file to write to (DRAW_COUNT)\n");
        return VK_ERROR_INITIALIZATION_FAILED;
    }
    VkQueryPoolCreateInfo counts = {
        .sType = VK_STRUCTURE_TYPE_QUERY_POOL_CREATE_INFO,
        .queryType = VK_QUERY_TYPE_PIPELINE_STATISTICS,
        .queryCount = MOST,
        .pipelineStatistics = VK_QUERY_PIPELINE_STATISTIC_CLIPPING_PRIMITIVES_BIT,
    };
    return create_pool(device, &counts, NULL, &pool);
}

static CALL create_instance(const VkInstanceCreateInfo *info, const VkAllocationCallbacks *allocator, VkInstance *made) {
    VkLayerInstanceCreateInfo *link = (VkLayerInstanceCreateInfo *)info->pNext;
    while (link && !(link->sType == VK_STRUCTURE_TYPE_LOADER_INSTANCE_CREATE_INFO && link->function == VK_LAYER_LINK_INFO))
        link = (VkLayerInstanceCreateInfo *)link->pNext;
    if (!link) return VK_ERROR_INITIALIZATION_FAILED;
    next_instance = link->u.pLayerInfo->pfnNextGetInstanceProcAddr;
    link->u.pLayerInfo = link->u.pLayerInfo->pNext;
    return ((PFN_vkCreateInstance)next_instance(NULL, "vkCreateInstance"))(info, allocator, made);
}

OUT PFN_vkVoidFunction VKAPI_CALL count_device(VkDevice of, const char *name);

static PFN_vkVoidFunction own(const char *name) {
    static const struct {
        const char *name;
        void *call;
    } calls[] = {
        {"vkCreateInstance", create_instance},
        {"vkCreateDevice", create_device},
        {"vkGetDeviceProcAddr", count_device},
        {"vkAllocateCommandBuffers", allocate_counted},
        {"vkBeginCommandBuffer", begin_counted},
        {"vkEndCommandBuffer", end_counted},
        {"vkQueuePresentKHR", present_counted},
        {"vkCreateGraphicsPipelines", pipelines_in_wires},
    };
    for (size_t i = 0; i < sizeof calls / sizeof *calls; i++)
        if (!strcmp(name, calls[i].name)) return (PFN_vkVoidFunction)calls[i].call;
    return NULL;
}

OUT PFN_vkVoidFunction VKAPI_CALL count_device(VkDevice of, const char *name) {
    PFN_vkVoidFunction found = own(name);
    return found ? found : next_device(of, name);
}

OUT PFN_vkVoidFunction VKAPI_CALL count_instance(VkInstance of, const char *name) {
    if (!strcmp(name, "vkGetInstanceProcAddr")) return (PFN_vkVoidFunction)count_instance;
    PFN_vkVoidFunction found = own(name);
    return found ? found : next_instance ? next_instance(of, name) : NULL;
}
